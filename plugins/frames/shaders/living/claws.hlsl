// A rusty hand with blades scratches the picture.
// K: 0-1 where it is, 2-5 each finger's tap, 6 age of the scratch, 7-8 from, 9-10 to, 11 how far.
// Made by `source/vivos/hlsl.py` from `source/vivos/garras.glsl`.

#define ZMAX .75
#define PASOS 50
#define FRENO .8
static float3 BA[4], JU[4], ME[4], PU[4];
static float2 RA[4];

void prepara() {
    for(int i=0;i<4;i++) {
        float f=float(i), t=-.46+f*.36;
        float tp=K(2+i);
        float2 o=float2(K(0), K(1));
        float2 b=float2(sin(t)*.56+.10, 1.50-.10*abs(f-1.4))+o;
        BA[i]=float3(b, .16);
        float2 d=normalize(float2(sin(t)*.62, -1.));
        float2 l=((float2)(0));
        JU[i]=float3(b+d*.20, .40+tp*.05);
        ME[i]=float3(b+d*.38, .34+tp*.12);
        PU[i]=float3(b+d*(1.02-.10*abs(f-1.3)), .06+tp*.34);
        RA[i]=PU[i].xy-o;
    }
}
static float gH, gC, gR, gN;
static float gt;

float map(float3 p) {
    gH=9.;
    gC=9.;
    gN=9.;
    gR=length(max(abs(float2(length(p.xy)-1.05, p.z))-float2(.020, .03), 0.))-.022-.006*n1(atan2(p.y, p.x)*14.,
        3.);
    float2 o=float2(K(0), K(1));
    if(p.y-o.y<.15)return gR;
    [loop] for(int i=ZERO;i<4;i++) {
        float h;
        gH=min(gH, min(cono(p, BA[i], JU[i], .070, .060), cono(p, JU[i], ME[i], .058, .044)));
        gN=min(gN, min(length(p-JU[i])-.074, length(p-ME[i])-.052));
        float3 v=PU[i]-ME[i], w=p-ME[i];
        float L=length(v);
        v/=L;
        h=dot(w, v);
        float3 s=normalize(cross(v, float3(0, 0, 1))), u=cross(s, v);
        float x=dot(w, s), z=dot(w, u), t=sat(h/L);
        float an=.060*pow(1.-t, .55)+.002;
        x-=-.03*sin(t*2.6);
        float d=max(max(abs(x)-an, (abs(z)+ (an-x*.0-abs(x))*-.16)-.012+.000), max(-h-.02, h-L));
        d=max(d, abs(z)-.016*(1.-t*.6)-.0);
        if(d<gC) {
            gC=d;
            gt=x/an;
        }
    }
    float3 q=p-float3(o, 0);
    float pa=elip(q-float3(.12, 1.62, .10), float3(.40, .24, .15));
    pa=smin(pa, cono(q, float3(.16, 1.66, .08), float3(.34, 2.2, .0), .22, .20), .08);
    gH=smin(gH, pa, .04);
    return min(min(gH, gN), min(gC*.8, gR));
}

Mat mat(float3 p, inout float3 n) {
    float d=map(p);
    float ox=n3(p*7.)*.6+n3(p*19.)*.4, fi=n3(p*60.);
    if(gR<=d+.0006) {
        float a=atan2(p.y, p.x);
        float3 c=lerp(float3(.10, .085, .08), float3(.34, .13, .05), ss(.45, .65, ox));
        float br=ss(.56, .72, n3(float3(p.xy*5., T*.25)));
        return made(c, .9, float3(1.5, .22, .02)*br*.45, .6);
    }
    if(gC*.8<=d+.0006) {
        float3 c=lerp(float3(.80, .83, .88), float3(.42, .20, .10), ss(.58, .74, ox)*.8);
        c=lerp(c, ((float3)(1.3)), ss(.55, .9, gt)*.5);
        c=lerp(c, float3(.30, .01, .01), ss(.52, .66, n3(p*11.+4.))*ss(.9, .2, length(p.xy))*.9);
        return made(c, 1., ((float3)(.01)), .9);
    }
    if(gN<=gH)return made(lerp(float3(.72, .52, .30), float3(.30, .13, .06), ss(.4, .65, ox)), 1., ((float3)(0)), .9);
    float3 c=lerp(float3(.17, .10, .065), float3(.36, .17, .08), ss(.42, .62, ox))*(.75+.5*fi);
    float co=abs(frac(p.y*9.+p.x*3.)-.5);
    c*=lerp(.45, 1., ss(.03, .07, co));
    n=normalize(n+(float3(fi, n3(p*60.+7.), .5)-.5)*.35);
    return made(c, .45, ((float3)(0)), .15);
}

float4 luces(float2 p, float z) {
    float3 c=((float3)(0));
    float a=0., r=length(p);
    if(K(6)<2.6&&r<1.&&z<.05) {
        float2 A=float2(K(7), K(8)), B=float2(K(9), K(10));
        [loop] for(int i=ZERO;i<4;i++) {
            float2 u=RA[i]+A, v=RA[i]+lerp(A, B, sat(K(11))), e=v-u, w=p-u;
            float L=length(e)+1e-4;
            float h=sat(dot(w, e)/(L*L));
            float x=dot(w, float2(-e.y, e.x))/L+(n1(h*9.+float(i)*5., 2.)-.5)*.030;
            float l=length(float2(x, length(w-e*h)>abs(x)+.03?length(w-e*h):0.));
            float an=.020*sin(PI*sat(h*.92+.06))+.003;
            float k=ss(an+PX, an-PX*.5, l)*step(.02, L);
            float vi=exp(-K(6)*1.1)*ss(2.6, 1.9, K(6));
            c+=float3(2.6, .55, .05)*(k*vi+halo(l, .016, .12)*vi*.8);
            c+=float3(1.8, 1.4, .9)*ss(an*.5+PX, 0., l)*exp(-K(6)*4.)*step(.02, L);
            a=max(a, k*ss(2.6, 1.6, K(6))*.85);
        }
    }
    if(K(11)>.02&&K(11)<.99) {
        [loop] for(int i=ZERO;i<12;i++) {
            float f=float(i);
            int j=i/3;
            float2 o=RA[j]+float2(K(0), K(1));
            float u=frac(T*5.+h1(f));
            float2 v=float2(h1(f+3.)-.5, .3+h1(f+5.)*.8);
            o+=v*u*.45-float2(0, .3*u*u);
            c+=float3(2.6, 1.3, .35)*halo(length(p-o), .012, .07)*(1.-u)*1.3;
        }
    }
    float an=atan2(p.y, p.x);
    float h=humo(p*2.2-float2(0, T*.45), T*.15);
    float ni=ss(.36, .80, h)*ss(1.62, 1.0, r)*ss(.96, 1.06, r);
    if(z<-5.) {
        c+=float3(.20, .045, .02)*ni*(.6+ss(1.4, 1., r));
        a=max(a, ni*.45);
    }
    return float4(c, a);
}
#define PASA_DE_LARGO
static float CERCA, TAPA;

float4 rayo(float2 p) {
#ifdef ANTES
    ANTES(p);
#endif
    float r=length(p);
    float3 C=((float3)(0));
    float A=0.;
    bool foto=r<1.;
    float z=ZMAX, fin=foto?0.:-ZMAX, d=1.;
    bool hit=false;
    CERCA=9.;
    [loop] for(int i=ZERO;i<PASOS;i++) {
        d=map(float3(p, z));
        CERCA=min(CERCA, d);
        if(d<.0025) {
            hit=true;
            break;
        }
        z-=d*FRENO;
        if(z<fin)break;
    }
    float3 q=float3(p, hit?z:.06), n=((float3)(0));
    float e0=max(.0022, PX*.25), ao=.35, som=1., s=.05, sf=1.;
    if(hit||foto) {
        int de=hit?0:16;
        [loop] for(int i=ZERO+de;i<17;i++) {
            float3 k=((float3)(0));
            float e=0.;
            if(i<4) {
                k=.5773*(2.*float3((((i+3)>>1)&1), ((i>>1)&1), (i&1))-1.)*e0;
            }
            else if(i<6) {
                if(i==4)n=normalize(n);
                e=.06+.10*float(i-4);
                k=n*e;
            }
            else if(i<16)k=SOL*s+n*.01;
            else k=float3(-.05, .08, 0);
            float h=map(q+k);
            if(i<4)n+=k*h;
            else if(i<6)ao+=h/e*.33;
            else if(i<16) {
                som=min(som, sat(.5+.5*h/(.10*s+.01)));
                s+=clamp(h, .03, .14);
                if(s>.9)i=17;
            }
            else sf=h;
            if(hit&&i==15)break;
        }
    }
    if(hit) {
        ao=sat(ao);
        som=som*som*(3.-2.*som);
        Mat m=mat(q, n);
        C=luzDe(m, n, ao, som);
        A=1.;
    }
    else if(foto)A=.55*ss(.16, -.02, sf);
    TAPA=A;
    float4 g=luces(p, hit?z:-9.);
    C+=g.rgb;
    A=max(A, sat(g.a));
    return float4(C, A);
}
