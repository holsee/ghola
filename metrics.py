"""Fixed protocol shared by the sample benchmark and camera review."""
import numpy as np,cv2
from observations import idx

def evaluate(data,identities,frames):
    v=data['template_vertex_positions'][idx]
    ib=data['vertex_identity_basis'][:,idx]
    eb=data['expression_basis'][:,idx]
    shapes=[v+np.einsum('i,ijk->jk',x,ib) for x in identities]
    scores=[]
    for o in frames:
        w,h=o['size']
        f=1.25*max(w,h)
        K=np.array([[f,0,w/2],[0,f,h/2],[0,0,1]],float)
        xy=o['points']
        good=(xy>0).all(1)&(xy<o['size']).all(1)&(o['var']<(max(w,h)*.015)**2)
        align=good&(np.arange(len(idx))%2==0)
        test=good&~align
        if min(align.sum(),test.sum())<40: raise ValueError('Too few confident landmarks. Retry in even light.')
        span=np.linalg.norm(np.ptp(xy[good],axis=0))
        delta=np.einsum('i,ijk->jk',o['expr'],eb)
        row=[]
        for s in shapes:
            xyz=s+delta
            ok,r,t=cv2.solvePnP(xyz[align],xy[align],K,None,flags=cv2.SOLVEPNP_SQPNP)
            if not ok: raise ValueError('Pose estimate failed. Please retry.')
            proj=cv2.projectPoints(xyz[test],r,t,K,None)[0].reshape(-1,2)
            row.append(float(100*np.linalg.norm(proj-xy[test],axis=1).mean()/span))
        scores.append([*row,int(test.sum())])
    a,b=np.mean(scores,axis=0)[:2]
    return dict(instant=float(a),precision=float(b),change=float(b-a),relative=float((b/a-1)*100),frames=scores)

def bundle(frames):
    return dict(idx=idx,size=frames[0]['size'],**{k:np.stack([o[k] for o in frames]) for k in ('identity','expr','rot','points','var')})

def payload(frames):
    import io
    b=io.BytesIO()
    np.savez(b,**bundle(frames))
    return b.getvalue()
