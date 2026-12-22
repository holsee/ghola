"""Bake static ambient visibility and preserve the GNM quad edges."""
import numpy as np
import json

d=np.load('head.npz')
v=d['template_vertex_positions']
g=d['vertex_groups']
q=d['quads']
shell=q[g[18,q].mean(1)>.5]
cornea=np.vstack((shell[:,[0,1,2]],shell[:,[2,3,0]]))
q=q[g[18,q].mean(1)<.5]
tri=np.vstack((q[:,[0,1,2]],q[:,[2,3,0]]))
n=np.zeros_like(v)
a,b,c=v[tri].transpose(1,0,2)
cross=np.cross(b-a,c-a)
for col in tri.T: np.add.at(n,col,cross)
n/=np.maximum(1e-10,np.linalg.norm(n,axis=1,keepdims=True))
edges=np.unique(np.sort(np.stack([q,np.roll(q,1,axis=1)],2).reshape(-1,2)),axis=0)
samples=np.vstack([v,v[edges].mean(1),v[q].mean(1)])
lit,total=np.zeros((2,len(v)))
for k in range(160):
    z=(k+.5)/80-1
    t=k*2.39996
    direction=np.array([np.sqrt(1-z*z)*np.cos(t),np.sqrt(1-z*z)*np.sin(t),z])
    u=np.array([-np.sin(t),np.cos(t),0])
    x,y,depth= ((samples-[0,.24,0])@np.array([u,np.cross(direction,u),direction]).T).T
    index=(x*450+128).astype(int)*256+(y*450+128).astype(int)
    buffer=np.full(256**2,-1.)
    np.maximum.at(buffer,index,depth)
    weight=(n@direction).clip(0)
    lit+=weight*(buffer[index[:len(v)]]-depth[:len(v)]<.0024)
    total+=weight
ao=lit/np.maximum(total,.001)
# Smooth sample noise over adjacent vertices without crossing sharp creases.
u,w=np.vstack([edges,edges[:,::-1]]).T
weight=(n[u]*n[w]).sum(1).clip(0)**4
degree=np.bincount(u,weight,minlength=len(v))
for _ in range(4):
    neighbors=np.bincount(u,weight*ao[w],minlength=len(v))
    ao=(2*ao+neighbors)/(2+degree)
ao[g[13]>.5]=.96
colors=np.zeros(len(v),int)
for i in [7,8,9,10,13,20,21]: colors[g[i]>.5]=i
with open('public/topology.json','w') as f:
    json.dump(dict(tri=tri.flatten().tolist(),cornea=cornea.flatten().tolist(),edge=edges[(g[1,edges]>.5).all(1)].flatten().tolist(),
                   colors=colors.tolist(),ao=ao.round(3).tolist(),
                   weights=d['skinning_weights'][[0,2,3]].astype(float).round(5).tolist()),f,separators=(',',':'))
