// An octopus holds the picture with its arms.
// K: 0 lets go, 1 squeezes, 2-3 where it looks, 4 blink, 5 breath.
// Made by `source/vivos/hlsl.py` from `source/vivos/pulpo.glsl`.

#define ZMAX .55
#define PASOS 54
#define FRENO .78
static float3 A1[8], B1[8], C1[8], B2[8], C2[8];

void prepara() {
    for(int i=0;i<8;i++) {
        float s=i<4?1.:-1.;
        int j=i<4?i:i-4;
        float k=float(j);
        float t=s*(.62+k*.70+.0*k);
        float w=T*(.9+.13*k)+k*1.9+(s<0.?2.2:0.);
        float ap=K(0), ag=K(1);
        float o=.13*sin(w), o2=.16*sin(w*1.3+1.);
        float2 u=float2(sin(t), cos(t)), v=float2(sin(t+s*.10+o*.6), cos(t+s*.10+o*.6));
        float q=t+s*(.34+o)*(1.-ag*.4), q2=t+s*(.70+o2)*(1.-ag*.9);
        A1[i]=float3(u*.90, -.20);
        B1[i]=float3(v*lerp(1.52, 1.40, ag), -.10);
        C1[i]=float3(float2(sin(q), cos(q))*lerp(lerp(1.03, 1.16, ap), .90, ag), .10);
        float3 tg=C1[i]-B1[i];
        float ri=lerp(lerp(.74, 1.12, ap), .42, ag);
        B2[i]=C1[i]+tg*.55+float3(0, 0, .03);
        C2[i]=float3(float2(sin(q2), cos(q2))*ri*(1.+.08*sin(w*1.7)), .08+.03*sin(w));
    }
}
#define ANTES mira
static int QUE;
static float2 DONDE;

float tira(float2 p, float2 a, float2 b) {
    float2 e=b-a, q=p-a;
    return length(q-e*sat(dot(q, e)/dot(e, e)));
}

float tramo(float2 p, float2 a, float2 b, float2 c) {
    float2 m=(a+2.*b+c)*.25;
    return min(tira(p, a, m), tira(p, m, c))-length(a-2.*b+c)*.0625;
}

void mira(float2 p) {
    QUE=0;
    DONDE=p;
    [loop] for(int i=ZERO;i<8;i++) {
        float d=min(tramo(p, A1[i].xy, B1[i].xy, C1[i].xy)-.125, tramo(p, C1[i].xy, B2[i].xy, C2[i].xy)-.088);
        if(d<.07)QUE+=1<<i;
    }
}
static float gT, gH, gO, gR, gh;
static float gs;

float cabezaP(float3 p) {
    float re=.02*K(5);
    float3 o=float3(abs(p.x), p.yz);
    float d=elip(p-float3(K(2)*.03, 1.40+re*.5, -.06), float3(.345-re, .345+re, .30));
    d=smin(d, elip(p-float3(0, 1.10, -.04), float3(.30, .20, .22)), .12);
    d=smin(d, length(o-float3(.205+K(2)*.02*sign(p.x), 1.215, .145))-.105, .05);
    return d;
}

float ojoP(float3 p) {
    return length(float3(abs(p.x), p.yz)-float3(.205+K(2)*.02*sign(p.x), 1.215, .172))-.092;
}

float map(float3 p) {
    gT=9.;
    gh=0.;
    bool solo=p.x==DONDE.x&&p.y==DONDE.y;
    [loop] for(int i=ZERO;i<8;i++) {
        if(solo?((QUE>>i)&1)==0:dot(p.xy, B1[i].xy)<-.1)continue;
        float h, g;
        float a=bezH(p, A1[i], B1[i], C1[i], .125, .088, h), b=bezH(p, C1[i], B2[i], C2[i], .088, .020, g);
        float d=smin(a, b, .02);
        if(d<gT) {
            gT=d;
            gh=a<b?h*.5:.5+g*.5;
            gs=float(i);
        }
    }
    gH=cabezaP(p);
    gO=ojoP(p);
    gR=length(float2(length(p.xy)-1.03, p.z))-.032;
    return min(min(smin(gT, gH, .06), gO), gR);
}

Mat mat(float3 p, inout float3 n) {
    float d=map(p);
    if(gR<=d+.0005)return made(float3(.62, .58, .78), 1., ((float3)(0)), 1.);
    if(gO<=d+.0005&&gO<gH+.02) {
        float3 o=p;
        float s=sign(p.x);
        float2 q=p.xy-float2(s*.205+K(2)*.02, 1.215)-float2(K(2), K(3))*.034;
        float l=length(q*float2(.62, 1.55+6.*K(4)))-.0;
        float3 c=lerp(float3(1.5, .95, .16), float3(.75, .28, .02), ss(.0, .085, length(q)));
        float3 em=c*.75*ss(.034, .040, l)*(1.-K(4));
        float pa=ss(.050, .062, (p.y-1.215)+K(4)*.16);
        if(pa>.5)return made(float3(.20, .03, .22), .9, ((float3)(0)), 0.);
        return made(((float3)(.02)), 1.8, em, 0.);
    }
    float3 a=float3(.30, .030, .34), b=float3(.62, .07, .40), z=float3(.95, .45, .52);
    float m=n3(p*9.), m2=n3(p*26.);
    float3 c=lerp(a, b, ss(.3, .7, m));
    c*=.8+.4*m2;
    float3 em=((float3)(0));
    if(gT<gH) {
        float r=length(p.xy);
        float s=gh*26.;
        float la=sat(dot(normalize(n.xy+1e-4), -normalize(p.xy)))*(gh>.42?1.:.3);
        float v=length(float2(frac(s)-.5, (la-.72)*1.6));
        c=lerp(c, z, ss(.35, .8, la)*.65);
        c=lerp(c, z*1.15, ss(.34, .26, v)*ss(.5, .6, la));
        c*=lerp(1., .45, ss(.10, .05, v)*ss(.5, .6, la));
        em=float3(.02, .55, .75)*ss(.16, .08, length(float2(frac(gh*9.+gs*.37)-.5, n.z-.93)))*.35*(.6+.4*sin(T
            *2.-gh*14.+gs));
    }
    else {
        float l=length(float2(abs(p.x)-.13-.05*sin(floor(p.y*9.)*3.), frac(p.y*9.)-.5)*float2(9., 1.));
        em=float3(.02, .55, .75)*ss(.30, .18, l)*ss(1.38, 1.45, p.y)*.30*(.6+.4*sin(T*2.+p.y*9.));
    }
    return made(c, 1.3, em, 0.);
}

float4 luces(float2 p, float z) {
    float3 c=((float3)(0));
    if(z>-5.)return ((float4)(0));
    [loop] for(int i=ZERO;i<12;i++) {
        float f=float(i), u=frac(T*(.16+.10*h1(f))+h1(f+4.));
        float2 o=float2((h1(f+8.+floor(T*(.16+.10*h1(f))+h1(f+4.)))-.5)*2.7+.07*sin(u*14.+f), -1.55+u*3.1);
        float R=.018+.030*h1(f+2.);
        float l=length(p-o);
        float k=ss(.014+PX*.5, .0, abs(l-R))*.55+ss(.014, .0, length(p-o-float2(-R*.35, R*.35)))*.9;
        c+=float3(.25, .95, 1.25)*k*ss(0., .1, u)*ss(1., .85, u)*.7;
    }
    return float4(c, 0);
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
