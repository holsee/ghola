"""Rigid fit of a fixed, expressed surface to the original frame."""
from observations import idx
import cv2
import numpy as np

def register(data,xyz,points,var,size,lens=1.25):
    w,h=size
    f=lens*max(w,h)
    K=np.array([[f,0,w/2],[0,f,h/2],[0,0,1]],float)
    template=data['template_vertex_positions'][idx]
    good=(points>0).all(1)&(points<size).all(1)&(var<(.015*max(w,h))**2)
    # Anchor to central facial skin, leaving cheek and jaw edges unconstrained.
    good &= (abs(template[:,0])<.05)&(template[:,1]>.21)&(data['vertex_groups'][1,idx]>.5)
    if good.sum()<80:raise ValueError('Keep your face visible')
    obj=xyz[idx[good]].astype(float)
    xy=points[good].astype(float)
    ok,r,t=cv2.solvePnP(obj,xy,K,None,flags=cv2.SOLVEPNP_SQPNP)
    if not ok:raise ValueError('Tracking lost')
    r,t=cv2.solvePnPRefineLM(obj,xy,K,None,r,t)
    R=cv2.Rodrigues(r)[0]
    camera=obj@R.T+t.T
    errors=np.linalg.norm(camera[:,:2]*f/camera[:,2:]+size/2-xy,axis=1)
    if camera[:,2].min()<.04 or not np.isfinite(errors).all() or np.median(errors)>.04*max(w,h):
        raise ValueError('Tracking lost')
    return R,t.ravel(),float(f)
