cbuffer Setup:register(b0){
  uint count; uint width; uint height; float factor;
  uint4 palette[257];
  float4 segments[512];
  float4 edges[257];
  uint2 origin;
};
RWTexture2D<unorm float4> outputTex:register(u0);
[numthreads(8,8,1)]
void main(uint3 pos:SV_DispatchThreadID){
 if(pos.x>=width||pos.y>=height)return;
 precise float best=1.e30;
 for(uint i=0;i<count;i++){
  precise float4 seg=segments[i*2];
  precise float2 v=float2(pos.xy)+0.5-seg.xy;
  precise float t=saturate((v.x*seg.z+v.y*seg.w)*segments[i*2+1].x);
  precise float2 delta=v-t*seg.zw;
  best=min(best,delta.x*delta.x+delta.y*delta.y);
 }
 precise float shade=sqrt(best)*factor;
 uint index=(uint)min(shade,1024.);
 if(index>0 && best<edges[index/4][index%4])index--;
 else if(index<1024 && best>=edges[(index+1)/4][(index+1)%4])index++;
 uint c=palette[index/4][index%4];
 outputTex[origin+pos.xy]=float4(c&255,(c>>8)&255,(c>>16)&255,c>>24)/255.;
}
