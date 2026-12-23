"""Loopback-only face fitting service. Inputs live only for one request."""
from native import native, Mesh
import asyncio
import os,precision,json
from observations import observe
from refine import refine
from projection import register
from functools import lru_cache
from aiohttp import web
from predict import cv2, np, detector, detect, Interpreter, infer

PORT=int(os.getenv("GHOLA_PORT") or os.getenv("GLOHA_PORT") or os.getenv("FORMA_PORT","18658"))
HOST=f"127.0.0.1:{PORT}"
data=dict(np.load("head.npz"))
I=np.eye(3,dtype=np.float32)
lock=asyncio.Lock()

def neutral(identity):
    return tuple(data['template_'+part+'_positions']+np.einsum('i,ijk->jk',identity,data[part+'_identity_basis'])
                 for part in ('vertex','joint'))

def motion(expr,pose,eyes):
    delta=np.einsum('i,ijk->jk',expr,data['expression_basis'])
    return np.concatenate((pose.ravel(),eyes.ravel(),delta.ravel())).astype('<f4')

def pack_view(identity,expr,pose,eyes):
    v,j=neutral(identity)
    result=np.concatenate((v.ravel(),j.ravel(),motion(expr,pose,eyes)))
    if not np.isfinite(result).all():
        raise ValueError("Invalid fit")
    return result.astype('<f4').tobytes()

@lru_cache
def mesh():
    if not os.getenv('GHOLA_REFERENCE'):
        return Mesh(data, [clip(i) for i in range(1,5)])

def pack(identity,expr,rot):
    if mesh():
        return mesh().predict('fit',identity,expr,rot)
    # Only GMR predictions have a camera-space root (Y down, Z forward).
    return pack_view(identity,expr,np.diag([1,-1,-1])@rot[0]@rot[1],rot[2:])

def pack_neutral(identity):
    # Profile coefficients describe the canonical Y-up mesh with no camera pose.
    return pack_view(identity,np.zeros(383,'f'),I,np.stack([I,I]))

@lru_cache
def model():
    return native('gmr') or Interpreter(model_path="model.tflite",num_threads=6).get_signature_runner("inference")

@lru_cache
def tracker():
    return detector()

@lru_cache
def clip(i):
    return dict(np.load(f'clip{i}.npz'))

@lru_cache
def live_map():
    # Regularized expression-only mapping trained on synthetic Veo frames.
    # No identity values are used for motion.
    X,Y=[np.vstack([clip(i)[k] for i in range(1,5)]) for k in ('b','expr')]
    return np.linalg.solve(X.T@X+np.eye(X.shape[1])*.45,X.T@Y).astype(np.float32)

def process(blob,path,ranges=()):
    frame=cv2.imdecode(np.frombuffer(blob,np.uint8),cv2.IMREAD_COLOR)
    if frame is None: raise ValueError("Unreadable image")
    result=detect(tracker(),frame,with_gap=True)
    if result is None: raise ValueError("No face found. Try a clear, front-facing portrait.")
    crop,b,pose,gap=result
    if path=='/camera-fit':
        pitch,yaw,_=cv2.RQDecomp3x3(pose)[0]
        if abs(pitch)>22 or abs(yaw)>24:
            raise ValueError("Face forward for the fit, then turn freely.")
        if cv2.Laplacian(cv2.cvtColor(crop,cv2.COLOR_RGB2GRAY),cv2.CV_32F).var()<12:
            raise ValueError("Move closer and hold still for a sharper fit.")
        points,var,size=observe(frame,tracker())
        identity,expr,rot=infer(model(),crop)
        return pack(refine(data,identity,expr,points,var,size),expr,rot)
    if path=='/fit': return pack(*infer(model(),crop))
    if path=='/regress':
        identity,expr,rot=infer(model(),crop)
        if mesh():return mesh().predict('regress',identity,expr,rot)
        return motion(expr,np.diag([1,-1,-1])@rot[0]@rot[1],rot[2:]).tobytes()
    b=precision.adjust(b,ranges)
    if mesh():return mesh().predict('track',b,pose),gap
    x=.32*(b[14]+b[15]-b[13]-b[16])
    y=.25*(b[11]+b[12]-b[17]-b[18])
    eye=cv2.Rodrigues(np.array([y,x,0.]))[0]
    return motion(b.astype(np.float32)@live_map(),pose,np.stack([eye,eye])).tobytes(),gap

def overlay(blob,path,ranges,strength,lens=1.25):
    n=len(data['template_vertex_positions'])*3
    if len(blob)<=4*n or path not in ('/regress','/track') or not 0<=strength<=1:
        raise ValueError('Invalid camera input')
    base=np.frombuffer(blob[:4*n],'<f4').reshape(-1,3)
    if not np.isfinite(base).all() or np.max(abs(base))>2:raise ValueError('Invalid mesh')
    image=blob[4*n:]
    result=process(image,path,ranges)
    packet,gap=result if path=='/track' else (result,None)
    frame=cv2.imdecode(np.frombuffer(image,np.uint8),cv2.IMREAD_COLOR)
    points,var,size=observe(frame,precision.guide_detector())
    delta=np.frombuffer(packet,'<f4')[27:].reshape(-1,3)
    R,t,f=register(data,base+strength*delta,points,var,size,lens)
    return np.r_[R.ravel(),t,f].astype('<f4').tobytes()+packet,gap

@web.middleware
async def local(req,handler):
    if req.host!=HOST or (req.method=='POST' and req.headers.get('Origin')!='http://'+HOST):
        raise web.HTTPForbidden()
    res=await handler(req)
    res.headers.update({'Cache-Control':'no-store','X-Frame-Options':'DENY',
        'Content-Security-Policy':"default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; img-src 'self' blob:; media-src 'self' blob:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'"})
    return res

async def analyze(req):
    blob=await req.read()
    async with lock:
        try:
            if req.path=='/overlay':
                body,gap=await asyncio.to_thread(overlay,blob,req.headers['X-Driver'],
                    json.loads(req.headers['X-Ranges']),float(req.headers['X-Strength']),float(req.headers.get('X-Lens',1.25)))
                return web.Response(body=body,headers={} if gap is None else {'X-Aperture':str(gap)})
            body=await asyncio.to_thread(process,blob,req.path,json.loads(req.headers.get("X-Ranges","[]")))
            if req.path=='/track':
                buf,gap=body
                return web.Response(body=buf,headers={'X-Aperture':str(gap)})
            return web.Response(body=body)
        except (ValueError,KeyError) as e:
            return web.Response(status=422,text=str(e))

async def sample(req):
    with np.load(f"image_0{req.match_info['id']}.npz") as d:
        return web.Response(body=pack(**d))

async def animate(req):
    d=clip(int(req.match_info['id']))
    k=int(req.match_info['frame'])%len(d['expr'])
    return web.Response(body=motion(d['expr'][k],d['pose'][k],d['rot'][k,2:]).tobytes())

async def index(req):
    return web.FileResponse("next/index.html")

app=web.Application(middlewares=[local],client_max_size=6*1024**2)
precision.install(app,HOST,lock,tracker,model,data,pack_neutral)
app.router.add_static('/next','next')
app.router.add_get('/',index)
app.router.add_post('/overlay',analyze)
app.router.add_post('/fit',analyze)
app.router.add_post('/camera-fit',analyze)
app.router.add_post('/track',analyze)
app.router.add_post('/regress',analyze)
app.router.add_get('/sample/{id:[1-4]}',sample)
app.router.add_get('/motion/{id:[1-4]}/{frame:[0-9]+}',animate)
app.router.add_static('/','public')
if __name__=='__main__':
    web.run_app(app,host='127.0.0.1',port=PORT,access_log=None)
