"""Google's same-person optimizer with a shorter CPU schedule."""
import sys
sys.path.insert(0,'.fitdeps')
import dataclasses, time
import numpy as np
from scipy.spatial.transform import Rotation
from gnm.prediction import gnm_loader
from gnm.prediction.fitter import first_order_fitter, forward,parameters,camera,collection,correspondences
from gnm.prediction.fitter.losses import face_losses
from gnm.prediction.fitter.processors import pnp_initializer
from gnm.prediction.fitter.scenarios import presets
from gnm.shape import gnm_jax,gnm_numpy

def solve(idx,points,var,identity,expr,rot,size):
    model=gnm_numpy.GNM.from_custom_file('head.npz')
    gnm_loader.register_fitter_vertex_groups(model)
    g=gnm_jax.GNM.from_gnm(model)
    cor=correspondences.LandmarkCorrespondences.create(indices=idx.astype('i'))
    w,h=map(int,size)
    mask=((points>=0)&(points<size)).all(-1)
    obs=collection.Collection.from_same_person_images(points,cor,weights=.5/np.maximum(var,.5),landmark_mask=mask)
    f=max(w,h)*1.25
    K=np.array([[f,0,w/2],[0,f,h/2],[0,0,1]],np.float32)
    cam=camera.Camera.from_opencv(intrinsic_matrix=K,world_to_camera=np.eye(4),image_size=(w,h),optimize_focal_length=True)
    r=Rotation.from_matrix(rot.reshape(-1,3,3)).as_rotvec().reshape(1,len(expr),1,4,3)
    params=parameters.FittingParameters.create(gnm=parameters.GNMParameters.create(
        identity=np.median(identity,0)[None,None,None],expression=expr[None,:,None],rotations=r,
        translation=np.tile([0,.25,.6],(1,len(expr),1,1))),camera=cam)
    obs,params=pnp_initializer.GNMPnPInitializer(gnm_np=model).process(obs,params)
    stage=presets.same_person_preset()[0]
    steps=350
    stage=dataclasses.replace(stage,num_steps=steps,learning_rate=presets.warmup_cosine_schedule(steps))
    fitter=first_order_fitter.FirstOrderFitter(stages=(stage,),forward_fn=lambda parameters,collection:forward.landmark_fitting_forward(gnm_jnp=g,parameters=parameters,collection=collection),losses=face_losses.build_face_loss(gnm_np=model))
    result=fitter.fit(obs,params).parameters
    print('focal',result.camera.focal_length.value,file=sys.stderr)
    return np.asarray(result.gnm.identity.value).reshape(253)

if __name__=='__main__':
    import io
    with np.load(io.BytesIO(sys.stdin.buffer.read())) as data:
        result=solve(**data)
    sys.stdout.buffer.write(result.astype('<f4').tobytes())
