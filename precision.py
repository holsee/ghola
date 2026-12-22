"""Session-scoped observations. No photo or profile is written by this service."""
import auto_fit
from time import monotonic
from guidance import assess, Hold, MIN_SPAN
import asyncio,json,sys,traceback
from aiohttp import web,WSMsgType
from predict import detect, infer, detector,cv2,np
from functools import lru_cache

@lru_cache
def guide_detector():
    return detector(2)
from observations import observe
from metrics import payload,evaluate

channels=[[44,45],[25],[38],[9,10],[3,4,5]]
def gains(b,neutral,k):
    group=channels[k]
    floor=float(np.mean(neutral[group]))
    span=float(np.mean(b[group]))-floor
    if span<MIN_SPAN[k]: raise ValueError('Make the expression clearer or skip this step')
    return [floor,float(np.clip([.85,.65,.78,.90,.70][k]/span,.7,1.6))]

def adjust(b,ranges):
    for group,r in zip(channels,ranges):
        if r is not None:
            floor,gain=r
            b[group]=np.clip((b[group]-floor)*gain,0,1)
    return b

def inspect(blob,det,step,frames,hold,run,auto=None):
    frame=cv2.imdecode(np.frombuffer(blob,np.uint8),cv2.IMREAD_COLOR)
    if frame is None:raise ValueError('Unreadable camera image')
    result=detect(det,frame,with_gap=True)
    if result is None:raise ValueError('Center one face inside the oval')
    crop,b,pose,gap=result
    gray=cv2.cvtColor(crop,cv2.COLOR_RGB2GRAY)
    if not 38<gray.mean()<223: raise ValueError('Try more even lighting')
    if cv2.Laplacian(gray,cv2.CV_32F).var()<14: raise ValueError('Hold still and check focus')
    points,var,size=observe(frame,det)
    confident=(var<(.015*max(size))**2)
    if np.any(center_border:=(points[confident]<0)|(points[confident]>=size)) and center_border.sum()>100:
        raise ValueError('Move back to show your whole face')
    if confident.sum()<270: raise ValueError('Move closer and keep your features visible')
    center=np.median(points[confident],axis=0)/size
    if np.max(abs(center-.5))>.21: raise ValueError('Move toward the center')
    if np.ptp(points[confident],axis=0).max()<min(size)*.28:raise ValueError('Move closer')
    pitch,yaw,roll=cv2.RQDecomp3x3(pose)[0]
    if abs(roll)>16:raise ValueError('Keep your head upright')
    if step:
        if not np.array_equal(size,frames[0]['size']):raise ValueError('Camera size changed. Restart capture.')
        pitch-=frames[0]['pitch']
        yaw-=frames[0]['yaw']
    issue=''
    if max(b[9],b[10])>.46:issue='Open both eyes'
    elif b[25]>.19 or max(b[44:46])>.48 or b[38]>.55:issue='Relax your mouth'
    span=0
    if step>=7:
        group=channels[step-7]
        span=float(np.mean(b[group]))-float(np.mean(frames[0]['b'][group]))
    info=assess(step,yaw,pitch,frames,issue,span)
    if not hold.update(info,monotonic()):return info
    hold.final=info
    if step<7:
        identity,expr,rot=infer(run(),crop)
        item=dict(identity=identity,expr=expr,rot=rot,points=points,var=var,size=size,b=b,
                    gap=gap,pitch=pitch,yaw=yaw,dy=yaw if step else 0,dp=pitch if step else 0)
        return item if auto is None else auto_fit.prepare(auto,item,frame,det)
    if abs(yaw)>14 or abs(pitch)>13:raise ValueError('Return to center')
    return gains(b,frames[0]['b'],step-7)

async def optimize(frames,data,ws):
    proc=await asyncio.create_subprocess_exec(sys.executable,'-B','solver.py',stdin=-1,stdout=-1)
    cancel=asyncio.create_task(ws.receive())
    try:
        task=asyncio.create_task(proc.communicate(payload(frames[:5])))
        for sec in range(180):
            done,_=await asyncio.wait([task,cancel],timeout=1,return_when=asyncio.FIRST_COMPLETED)
            if cancel in done:return
            if done:break

            await ws.send_json(dict(elapsed=sec+1))
        else:raise RuntimeError('Fit timed out')
        output,_=task.result()
        identity=np.frombuffer(output,'<f4')
        if proc.returncode or len(identity)!=253 or not np.isfinite(identity).all():raise RuntimeError('Optimizer failed')
        pair=[frames[0]['identity'],identity]
        baseline=float(np.clip(np.median([f['gap'] for f in frames[:5]]),0,.010))
        return dict(pair=[x.tolist() for x in pair],baseline=baseline,metrics=evaluate(data,pair,frames[5:]))
    finally:
        cancel.cancel()
        await asyncio.gather(cancel,return_exceptions=True)
        if proc.returncode is None:
            proc.terminate()
            await proc.wait()
        await asyncio.gather(task,return_exceptions=True)

def install(app,host,lock,tracker,model,data,pack_neutral):
    async def guide(req):
        if req.headers.get('Origin')!='http://'+host: raise web.HTTPForbidden()
        ws=web.WebSocketResponse(receive_timeout=90)
        await ws.prepare(req)
        auto='auto' in req.query
        initial=await ws.receive_bytes() if auto else None
        frames,ranges=[],[]
        hold=Hold()
        try:
            async for m in ws:
                step=len(frames)+len(ranges)
                if m.type==WSMsgType.TEXT and m.data=='skip' and step>=7:
                    ranges.append(None)
                elif m.type==WSMsgType.BINARY:
                    try:
                        async with lock:
                            item=await asyncio.to_thread(inspect,m.data,guide_detector(),step,frames,hold,model,data if auto else None)
                        if isinstance(item,dict) and 'hint' in item:
                            await ws.send_json(item)
                            continue
                        if step<7:frames.append(item)
                        else:ranges.append(item)
                    except ValueError as e:
                        hold=Hold()
                        await ws.send_json(dict(hint=str(e)))
                        continue
                else:break
                await ws.send_json(dict(step=step+1,captured=m.type==WSMsgType.BINARY,**getattr(hold,"final",{})))
                hold=Hold()
                if auto and step==6:
                    del m
                    try:
                        result=await asyncio.to_thread(auto_fit.solve,data,frames,initial)
                        await ws.send_json(dict(refinement=result))
                    except ValueError as e:
                        await ws.send_json(dict(error=str(e)))
                    break
                if step==11:
                    del m
                    result=await optimize(frames,data,ws)
                    if result:await ws.send_json(dict(**result,ranges=ranges))
                    break
        except Exception:
            if not ws.closed:
                traceback.print_exc()
                await ws.send_json(dict(error='Capture interrupted. Please try again.'))
        return ws

    async def demo(req):
        i=int(req.match_info['i'])
        with np.load(f'precision{i}.npz') as f,open('results.json') as results:
            return web.json_response(dict(pair=[f[k].tolist() for k in ('instant','precision')],metrics=json.load(results)[i-1],ranges=[]))
    async def shape(req):
        x=np.frombuffer(await req.read(),'<f4')
        if x.shape!=(253,) or not np.isfinite(x).all() or max(abs(x))>40:raise web.HTTPBadRequest()
        return web.Response(body=pack_neutral(x))
    app.router.add_get('/guide',guide)
    app.router.add_get('/demo/{i:[1-4]}',demo)
    app.router.add_post('/shape',shape)
