import glob,os,re,subprocess,sys,collections
D=sys.argv[1]; W=D+'_w'; os.makedirs(W,exist_ok=True)
COMMON='''
float4 _Time; float4 _ScreenParams; float4x4 unity_ObjectToWorld; float4x4 unity_WorldToObject; float4x4 UNITY_MATRIX_V; float4x4 UNITY_MATRIX_VP;
'''
BUILTIN=COMMON+'''
float4 _WorldSpaceLightPos0; float4 _LightColor0; float3 ShadeSH9(float4 n){return n.xyz;}
#define UNITY_FOG_COORDS(i) float fogCoord : TEXCOORD##i;
#define UNITY_TRANSFER_FOG(o,p) o.fogCoord=p.z
#define UNITY_APPLY_FOG(c,col) col=col*c
#define UNITY_DECLARE_DEPTH_TEXTURE(n) Texture2D n
#define SAMPLE_DEPTH_TEXTURE_PROJ(t,c) t.SampleLevel(kiln_ss,(c).xy/(c).w,0.0).r
#define UNITY_PROJ_COORD(c) c
#define LinearEyeDepth(d) (d)
#define ComputeScreenPos(p) (p)
#define COMPUTE_EYEDEPTH(o) o=v.vertex.z
#define UnityObjectToClipPos(v) mul(UNITY_MATRIX_VP,mul(unity_ObjectToWorld,float4((v).xyz,1.0)))
float3 _WorldSpaceCameraPos; typedef float4 fixed4;
struct appdata_base { float4 vertex:POSITION; float3 normal:NORMAL; float4 texcoord:TEXCOORD0; };
struct v2f_img { float4 pos:SV_POSITION; float2 uv:TEXCOORD0; };
struct appdata_img { float4 vertex:POSITION; float2 texcoord:TEXCOORD0; };
v2f_img vert_img(appdata_img v){ v2f_img o; o.pos=v.vertex; o.uv=v.texcoord; return o; }
'''
URP=COMMON+'''
#define PI 3.14159265359
struct Light { float3 direction; float3 color; }; float3 kiln_ld; float3 kiln_lc; Light GetMainLight(){ Light l; l.direction=kiln_ld; l.color=kiln_lc; return l; }
float3 SampleSH(float3 n){return n;} float ComputeFogFactor(float z){return z;} float3 MixFog(float3 c,float f){return c*f;}
struct Attributes { float4 p:POSITION; float2 t:TEXCOORD0; }; struct Varyings { float4 positionCS:SV_POSITION; float2 texcoord:TEXCOORD0; };
Varyings Vert(Attributes a){ Varyings o; o.positionCS=a.p; o.texcoord=a.t; return o; }
Texture2D _BlitTexture; SamplerState sampler_LinearClamp;
#define SAMPLE_TEXTURE2D_X_LOD(t,s,uv,l) t.SampleLevel(s,uv,l)
'''
fails=collections.OrderedDict(); n=0
for f in sorted(glob.glob(D+'/*.shader')):
    t=open(f).read(); urp=os.path.basename(f).startswith('urp_')
    m=re.search(r'(?:HLSLPROGRAM|CGPROGRAM)(.*?)(?:ENDHLSL|ENDCG)',t,re.S); body=m.group(1)
    vs=re.search(r'#pragma vertex (\w+)',body).group(1); fs=re.search(r'#pragma fragment (\w+)',body).group(1)
    body=body.replace('sampler2D','Texture2D')
    body=re.sub(r'#(pragma|include).*','',body)
    body=body.replace('tex2Dlod(s, float4(uv.x, 1.0 - uv.y, 0.0, l))','s.SampleLevel(kiln_ss, float2(uv.x, 1.0 - uv.y), l)').replace('tex2D(s, float2(uv.x, 1.0 - uv.y))','s.Sample(kiln_ss, float2(uv.x, 1.0 - uv.y))').replace('tex2Dlod(_MainTex, float4(uv.x, 1.0 - uv.y, 0.0, 0.0))','_MainTex.SampleLevel(kiln_ss, float2(uv.x, 1.0 - uv.y), 0.0)').replace('sampler2D','Texture2D')
    src='SamplerState kiln_ss;\n'+(URP if urp else BUILTIN)+body
    for stage,ep in (('vert',vs),('frag',fs)):
        p=os.path.join(W,os.path.basename(f)[:-7]+'.'+stage); open(p,'w').write(src); n+=1
        r=subprocess.run(['glslangValidator','-D','-V','-e',ep,'--auto-map-bindings','--auto-map-locations','-o','/dev/null','-S',stage,p],capture_output=True,text=True)
        if r.returncode!=0:
            hs=(URP if urp else BUILTIN).count('\n')
            errs=[l for l in (r.stdout+r.stderr).splitlines() if ('ERROR' in l or 'error' in l) and 'compilation terminated' not in l and 'compilation errors' not in l] or [(r.stdout+r.stderr)[:160]]
            fails[p]=errs[:3]
print('checked',n,'failed',len(fails))
sig=collections.Counter()
for p,e in fails.items():
    for l in e[:1]: sig[re.sub(r"^ERROR: [^ ]*:\d+: ",'',l)[:110]]+=1
for k,v in sig.most_common(25): print(v,k)
for p,e in list(fails.items())[:4]: print(os.path.basename(p),e[:2])
