import numpy as np
d=np.load('head.npz')
q=d['quads']
v=d['template_vertex_positions']*1000
edges=np.vstack([q[:,[i,(i+1)%4]] for i in range(4)])
def trace(a,b):
    ring=[a,b]
    for i in range(16):
        near=set(edges[edges[:,0]==b,1])
        prev=set(q[((q==b).any(1))&((q==a).any(1))].ravel())
        if len(near-prev)!=1:break
        a,b=b,(near-prev).pop()
        ring.append(int(b))
    return ring
def build():
    import json
    mirror=d['mirror_indices']
    pairs=[]
    for a,b,c,e in [(12282,4580,12280,4577),(12275,4579,12281,4578)]:
        for i,(u,l) in enumerate(zip(trace(a,b)[:14],trace(c,e)[:14])):
            taper=round((1-(i/14)**2)**.85,4)
            pairs.append((u,l,taper))
            if i:pairs.append((int(mirror[u]),int(mirror[l]),taper))
    # Diffuse displacements within the surface graph, never across the oral slit.
    vertices=np.array(pairs,dtype=int)[:,:2].ravel()
    A=np.zeros((len(v),len(vertices)),'f')
    A[vertices]=np.eye(len(vertices))
    u,w=edges.T
    degree=np.bincount(u,minlength=len(v))[:,None]
    for _ in range(18):
        B=np.zeros_like(A)
        np.add.at(B,u,A[w])
        A=B/(degree+.15)
        A[vertices]=np.eye(len(vertices))
    i,j=np.where(A>.001)
    with open('next/contact.json','w') as f:
        json.dump(dict(pairs=pairs,ids=i.tolist(),anchors=j.tolist(),weight=A[i,j].round(5).tolist()),f,separators=(',',':'))
if __name__=='__main__':build()
