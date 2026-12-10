// Owned replacement of the same XYZRHW/color/specular/alpha rules as shaders.wgsl.
cbuffer Params : register(b0) { float4 viewport; uint4 alpha; };
Texture2D image : register(t0); SamplerState filtering : register(s0);
struct Input { float4 position:POSITION; float4 color:COLOR0; float4 specular:COLOR1; float2 uv:TEXCOORD0; };
struct Output { float4 position:SV_POSITION; float4 color:COLOR0; float3 specular:COLOR1; float2 uv:TEXCOORD0; };
Output vertex_main(Input v) {
 Output o; float w=1.0/v.position.w;
 float2 n=(v.position.xy+0.5-viewport.xy)/viewport.zw;
 o.position=float4((n.x*2.0-1.0)*w,(1.0-n.y*2.0)*w,v.position.z*w,w);
 o.color=v.color.bgra;o.specular=v.specular.bgr;o.uv=v.uv;return o;
}
bool compare_alpha(uint v,uint r,uint f){
 if(f==1)return false;if(f==2)return v<r;if(f==3)return v==r;
 if(f==4)return v<=r;if(f==5)return v>r;if(f==6)return v!=r;if(f==7)return v>=r;return true;
}
float4 fragment_main(Output v):SV_TARGET {
 float4 c=v.color;if(alpha.w!=0)c*=image.Sample(filtering,v.uv);
 uint a=(uint)round(saturate(c.a)*255.0);
 if(alpha.x!=0&&!compare_alpha(a,alpha.z,alpha.y))discard;
 return float4(saturate(c.rgb+v.specular),c.a);
}
struct Full { float4 position:SV_POSITION;float2 uv:TEXCOORD0; };
Full present_vertex(uint id:SV_VertexID){
 Full o;float2 p=float2((id<<1)&2,id&2);o.position=float4(p.x*2-1,1-p.y*2,0,1);o.uv=p;return o;
}
float4 present_fragment(Full v):SV_TARGET{return float4(image.Sample(filtering,v.uv).rgb,1);}
