"""Fast local perspective fit to the GLR observations from one webcam frame."""
import cv2
import numpy as np
from observations import idx

def refine(data, identity, expr, points, var, size):
    w,h=size
    f=1.25*max(w,h)
    K=np.array([[f,0,w/2],[0,f,h/2],[0,0,1]],float)
    template=data['template_vertex_positions'][idx]
    visible=(points>0).all(1)&(points<size).all(1)&(var<(.025*max(w,h))**2)
    # Avoid fitting the neck, mobile eyeballs and oral cavity.
    visible &= (template[:,1]>.17)&(data['vertex_groups'][1,idx]>.5)
    if visible.sum()<180:raise ValueError('Move closer and keep your whole face visible.')
    ids=idx[visible]
    xy=points[visible].astype(float)
    sigma=np.sqrt(var[visible].clip(.5))
    v=template[visible]
    cheeks=(np.abs(v[:,0])>.04)&(v[:,1]<.305)
    B=data['vertex_identity_basis'][:,ids]
    E=data['expression_basis'][:,ids]
    ref=v+np.einsum('i,ijk->jk',identity,B)+np.einsum('i,ijk->jk',expr,E)
    # Allow expression adjustment as nuisance variables, so a smile or blink
    # is not baked into identity. Keep finer modes at their GMR predictions.
    modes=np.r_[0:12,100:112,200:230]
    basis=np.concatenate([B[:100],E[modes]]).astype(float)
    x=np.zeros(len(basis))
    for _ in range(5):
        xyz=ref+np.einsum('i,ijk->jk',x,basis)
        ok,r,t=cv2.solvePnP(xyz,xy,K,None,flags=cv2.SOLVEPNP_SQPNP)
        if not ok:raise ValueError('Please face the camera and retry.')
        proj,J=cv2.projectPoints(xyz,r,t,K,None)
        residual=xy-proj.reshape(-1,2)
        R=cv2.Rodrigues(r)[0]
        # Translation derivatives are image derivatives wrt camera-space XYZ.
        jac=np.einsum('vij,jk,dvk->vid',J[:,3:6].reshape(-1,2,3),R,basis)
        robust=1/np.sqrt(1+(np.linalg.norm(residual,axis=1)/(3*sigma))**2)
        weight=np.sqrt(robust*(1+cheeks*1.5))/sigma
        A=np.column_stack((jac.reshape(-1,len(x)),J[:,:6]))
        A*=np.repeat(weight,2)[:,None]
        rhs=A.T@(residual*weight[:,None]).ravel()
        H=A.T@A
        reg=np.r_[np.full(100,4.),np.full(len(modes),2.)]
        H[np.arange(len(x)),np.arange(len(x))]+=reg
        rhs[:len(x)]-=reg*x
        x+=.8*np.linalg.solve(H,rhs)[:len(x)]
    fixed=identity.copy()
    fixed[:100]+=np.clip(x[:100],-2,2)
    if not np.isfinite(fixed).all():raise ValueError('Unstable fit. Please retry.')
    return fixed
