"""Local camera-first refinement of a locked GNM surface."""
import base64
from predict import mp,np,cv2
from observations import idx
from projection import register

levels=np.array([.18,.30,.43,.55,.65,.75,.82])
oval=np.array([10,338,297,332,284,251,389,356,454,323,361,288,397,365,379,378,400,377,152,148,176,149,150,136,172,58,132,93,234,127,162,21,54,103,67,109])
contour=np.stack([oval,np.roll(oval,1)],axis=1)
def section(xy,lines,y):
    a,b=xy[lines].transpose(1,0,2)
    ok=(a[:,1]>y)!=(b[:,1]>y)
    a,b=a[ok],b[ok]
    xx=a[:,0]+(y-a[:,1])*(b[:,0]-a[:,0])/(b[:,1]-a[:,1])
    if not len(xx):raise ValueError('Keep your chin and cheeks visible')
    return np.array([xx.min(),xx.max()])


def boundary(d):
    if hasattr(boundary,"cached"):return boundary.cached
    g=d['vertex_groups']
    q=d['quads']
    q=q[((g[1]>.5)&(g[22]<.5)&(d['skinning_weights'][0]<.25))[q].all(1)]
    edges=np.stack([q,np.roll(q,1,axis=1)],axis=-1).reshape(-1,2)
    boundary.cached=np.unique(np.sort(edges,axis=1),axis=0).T
    return boundary.cached

def prepare(d,o,image,det):
    size=o['size']
    face=det.detect(mp.Image(image_format=mp.ImageFormat.SRGB,data=cv2.cvtColor(image,cv2.COLOR_BGR2RGB)))
    if len(face.face_landmarks)!=1:raise ValueError('Keep one face in view')
    src=np.array([(p.x,p.y) for p in face.face_landmarks[0]])*size
    eye=src[[33,133,362,263]].mean(0)
    u=src[263]-src[33]
    u/=np.linalg.norm(u)
    axes=np.array([u,[-u[1],u[0]]])
    ref=(src-eye)@axes.T
    h=ref[152,1]
    xy=o['points']
    good=(xy>0).all(1)&(xy<size).all(1)&(o['var']<(.015*max(size))**2)
    templ=d['template_vertex_positions'][idx]
    skin=(d['vertex_groups'][1,idx]>.5)&(templ[:,1]>.17)
    anchor=(abs(templ[:,0])<.05)&(templ[:,1]>.21)&skin
    test=good&skin&~anchor
    if not np.isfinite(ref).all() or h<60 or test.sum()<60 or (src[oval]<2).any() or (src[oval]>size-2).any():
        raise ValueError('Keep both cheeks and chin clearly in frame')
    widths=[np.ptp(section(ref,contour,y)) for y in levels*h]
    if not np.isfinite(widths).all() or min(widths)<.35*h or max(widths)>1.8*h:
        raise ValueError('Check lighting and uncover both cheeks')
    o.update(eye=eye,axes=axes,h=h,widths=np.asarray(widths),test=test,data=d,
        span=np.linalg.norm(np.ptp(xy[good],axis=0)),
        delta=np.einsum('i,ijk->jk',o['expr'],d['expression_basis']))
    return o

def project(o,shape,f,preview=False):
    xyz=shape+o['delta']
    size=o['size']
    R,t,pixels=register(o['data'],xyz,o['points'],o['var'],size,f)
    if preview:
        return encode(np.r_[R.ravel(),t,pixels,np.eye(3).ravel(),o['rot'][2:].ravel(),o['delta'].ravel()])
    cam=xyz@R.T+t
    uv=cam[:,:2]/cam[:,2:]*pixels+size/2
    x,y=((uv-o['eye'])@o['axes'].T).T
    a,b=boundary(o['data'])
    ya,yb=y[a],y[b]
    widths=[]
    for z in levels*o['h']:
        cross=(ya>z)!=(yb>z)
        l,r=a[cross],b[cross]
        widths.append(np.ptp(x[l]+(z-y[l])*(x[r]-x[l])/(y[r]-y[l])))
    e=(uv[idx]-o['points'])[o['test']]*100/o['span']
    return 100*(widths/o['widths']-1),e

def batch(frames,s,f):
 rows=[project(o,s,f) for o in frames]
 return np.stack([r[0] for r in rows]),np.concatenate([r[1] for r in rows])
def score(frames,s,f,start):
 w,e=batch(frames,s,f)
 return np.median(abs(w)) + 4*np.mean(np.linalg.norm(e,axis=1))+10*np.log(f/start)**2
def fit(frames,s,f,B,g):
 w,e=batch(frames,s,f)
 # Consistency across views and nontrivial offsets. No assumed width direction.
 med=np.median(w,axis=0)
 use=(abs(med)>1)&((np.sign(w)==np.sign(med)).sum(0)>=4)
 def vector(w,e):
  return np.r_[w[:,use].ravel()/3, e.ravel()*.25]
 y=vector(w,e)
 if not use.any():return np.zeros(len(B))
 J=np.stack([(vector(*batch(frames,s+.04*basis,f))-y)/.04 for basis in B],axis=1)
 weight=1/np.sqrt(1+(y/1.5)**2)
 x=-np.linalg.solve(J.T@(J*weight[:,None])+np.eye(len(B))*12,J.T@(weight*y))
 delta=np.einsum('i,ijk->jk',x,B)

 rms=np.sqrt((delta[g[1]>.5]**2).sum(1).mean())
 return x*min(1,.0015/max(rms,1e-10),.004/max(np.linalg.norm(delta,axis=1).max(),1e-10))

def encode(values):
    return base64.b64encode(values.astype('<f4').tobytes()).decode()

def errors(o,s,f):
    w,e=project(o,s,f)
    return [abs(w[1]),abs(w[5]),np.linalg.norm(e,axis=1).mean()]

def decision(scores,changed):
    # Percentage points. Reject a mean regression or a large single-view loss.
    mean=scores.mean(axis=1)
    names=['cheek','jaw','landmark']
    def check(i,j):
        diff=mean[i]-mean[j]
        for k in range(3):
            if diff[k]>[.25,.35,.025][k] or (scores[i,:,k]-scores[j,:,k]).max()>[.75,1,.06][k]:
                return names[k]+' error increased'
        if not (diff<[-.25,-.35,-.025]).any():return 'the gain was too small'
        if diff@[1,1,8]>-.2:return 'the overall gain was too small'
        return ''
    cam=check(1,0)
    reason=(check(2,0) or check(2,1)) if changed else 'the outline mismatch was inconsistent'
    if not reason:return 2,'The shared shape passed both regional checks against the original and camera-only fits.'
    if not cam:return 1,'Keep the shape. The camera improved alignment. Shape declined because '+reason+'.'
    return 0,'Keep your fit. Camera declined because '+cam+'. Shape declined because '+reason+'.'

def solve(d,frames,packet):
    n=len(d['template_vertex_positions'])*3
    buf=np.frombuffer(packet,'<f4')
    if len(buf)!=n+13 or not np.isfinite(buf).all() or not 1<=buf[0]<=1.6:raise ValueError('Invalid starting fit')
    start=float(buf[0])
    s=buf[1:n+1].reshape(-1,3)
    train,checks=frames[:5],frames[5:]
    f=float(min([start,*np.arange(1,1.57,.03125)],key=lambda k:score(train,s,k,start)))
    B=d['vertex_identity_basis'][:20]
    x=fit(train,s,f,B,d['vertex_groups'])
    candidate=s+np.einsum('i,ijk->jk',x,B)
    joints=buf[n+1:]+np.einsum('i,ijk->jk',x,d['joint_identity_basis'][:20]).ravel()
    options=[(s,start),(s,f),(candidate,f)]
    scores=np.array([[errors(o,*pair) for o in checks] for pair in options])
    if not np.isfinite(scores).all() or scores[0,:,2].max()>3 or scores[0,:,:2].max()>25:
        raise ValueError('Unreliable check views. Confirm this is your fit and try again in even light.')
    choice,why=decision(scores,np.any(x))
    if not np.any(x):why+=' No shape change was fitted.'
    return dict(choice=choice,reason=why,scores=scores.tolist(),lens=f,
                shape=encode(np.r_[candidate.ravel(),joints]),
                packets=[[project(o,*pair,preview=True) for pair in options] for o in checks])
