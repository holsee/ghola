import {readFileSync,writeFileSync,copyFileSync,mkdirSync} from 'node:fs'
import {unzipSync} from 'fflate'
const dir='public/generated/'
mkdirSync(dir,{recursive:true})
copyFileSync('target/wasm32-unknown-unknown/release/ghola.wasm',dir+'ghola.wasm')
function archive(path:string){
 const files=unzipSync(readFileSync(path+'.npz'))
 return (name:string)=>{
   const b=files[name+'.npy']
   const start=10+b[8]+256*b[9]
   const header=new TextDecoder().decode(b.subarray(10,start))
   if(!header.includes("'<f4'")||!header.includes("'fortran_order': False"))throw Error(path+' '+name)
   return Buffer.from(b.buffer,b.byteOffset+start,b.length-start)
 }
}
const head=archive('head')
writeFileSync(dir+'basis.bin',Buffer.concat(['template_vertex_positions','template_joint_positions','vertex_identity_basis','joint_identity_basis','expression_basis'].map(head)))
for(let i=1;i<=4;i++){
 const image=archive('image_0'+i), clip=archive('clip'+i)
 writeFileSync(dir+'image'+i+'.bin',Buffer.concat(['identity','expr','rot'].map(image)))
 writeFileSync(dir+'clip'+i+'.bin',Buffer.concat(['expr','pose','rot'].map(clip)))
}
