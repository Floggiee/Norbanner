// Lightning between the poles of a ring of coils.
// K: 0 how near the mouse is, 1-2 where, 3 discharge, 4 turn, 5-6 from which pole to which, 7 how strong.
// Made by `source/vivos/hlsl.py` from `source/vivos/tormenta.glsl`.

#define ZMAX .30
#define PASOS 34
#define FRENO .9
#define NB 6.
static float2 BO[6];

void prepara() {
    for(int i=0;i<6;i++) {
        float a=K(4)+float(i)*TAU/NB;
        BO[i]=float2(sin(a), cos(a))*1.20;
    }
}
static int gM;

float map(float3 p) {
    float r=length(p.xy), a=atan2(p.x, p.y)-K(4);
    float d=length(float2(r-1.10, p.z))-.066-.008*sin(a*96.);
    gM=0;
    float s=abs(mod(a+PI/NB, TAU/NB)-PI/NB)*r;
    float b=max(abs(length(float2(r-1.10, p.z))-.070)-.018, s-.085);
    if(b<d) {
        d=b;
        gM=1;
    }
    float3 q=float3(s, r-1.10, p.z);
    b=cono(q, float3(0, .06, 0), float3(0, .16, .0), .040, .022);
    if(b<d) {
        d=b;
        gM=2;
    }
    b=length(q-float3(0, .215, 0))-.055;
    if(b<d) {
        d=b;
        gM=3;
    }
    b=length(float2(r-1.015, p.z-.02))-.018;
    if(b<d) {
        d=b;
        gM=4;
    }
    return d;
}

Mat mat(float3 p, inout float3 n) {
    map(p);
    float f=.5+.5*K(3)+.25*K(0);
    float3 e=float3(.25, .45, 1.6);
    float pa=h1(floor(T*16.))*.5+.6;
    if(gM==0)return made(float3(1.05, .50, .22), 1., e*.05*pa, 1.);
    if(gM==1)return made(float3(.16, .17, .21), 1., ((float3)(0)), 1.);
    if(gM==2)return made(float3(.90, .90, .95), 1.3, e*.05, 0.);
    if(gM==3)return made(float3(.75, .80, .95), 1., float3(.7, .9, 2.4)*(.35+.9*f*pa)*(.3+.7*pow(sat(n.z), 2.)), 1.);
    return made(((float3)(.02)), 1., float3(.35, .7, 2.4)*(.5+.5*sin(atan2(p.y, p.x)*3.+T*5.))*f, 0.);
}

float4 luces(float2 p, float z) {
    float r=length(p);
    float3 c=((float3)(0));
    float3 A=float3(.40, .62, 2.1), V=float3(1.1, .35, 2.1);
    [loop] for(int i=ZERO;i<6;i++) {
        float f=float(i);
        float k=floor(T*2.6+f*.37);
        float on=step(.35-.35*K(3), h1(k+f*7.1));
        float u=K(4)+f*TAU/NB;
        c+=lerp(A, V, h1(f+k))*arcoR(p, u+.03, TAU/NB-.06, 1.235, f*5.+k, .30)*on*1.3;
        float l=length(p-BO[i]*1.095);
        c+=A*halo(l, .05, .26)*.9*(.6+.6*h1(floor(T*16.)+f));
    }
    if(K(7)>.01) {
        int a=int(K(5)), b=int(K(6));
        float2 u=BO[a]*1.095, w=BO[b]*1.095;
        float g=chispazo(p, u, w, K(5)*3.+K(6), .42);
        c+=(A*g+((float3)(1.3))*g*g*.35)*K(7)*1.5;
    }
    if(K(0)>.05) {
        float2 m=float2(K(1), K(2));
        [loop] for(int i=ZERO;i<6;i++) {
            float d=length(BO[i]-m);
            float s=ss(1.75, .7, d)*K(0);
            if(s<.02)continue;
            float g=chispazo(p, BO[i]*1.095, m, float(i)*9., .34);
            c+=(lerp(A, V, .35)*g+((float3)(1.2))*g*g*.3)*s*1.1;
        }
        float l=length(p-m);
        c+=A*halo(l, .06, .36)*1.2*K(0)*(.7+.5*h1(floor(T*20.)));
    }
    if(K(3)>.01) {
        [loop] for(int i=ZERO;i<6;i++) {
            float2 o=mul(float2(.10, 0), rot(float(i)*1.1));
            float g=chispazo(p, BO[i]*1.095, o, float(i)*13.+2., .40);
            c+=(A*g+((float3)(1.4))*g*g*.35)*K(3)*1.4;
        }
        c+=float3(.8, .9, 1.8)*halo(r, .16, 1.1)*K(3)*K(3);
    }
    if(z<-5.&&r<1.)c+=A*pow(ss(.70, 1., r), 2.)*.22*(.5+.6*h1(floor(T*12.)));
    float g=max(c.r, max(c.g, c.b));
    return float4(c, g*.45);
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
