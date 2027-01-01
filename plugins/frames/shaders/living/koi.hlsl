// Two koi seen from above.
// K: 0-4 x, y, heading, fins and bend of one, 5-9 of the other, 10 age of the ripple, 11-12 where.
// Made by `source/vivos/hlsl.py` from `source/vivos/koi.glsl`.

#define ZMAX .40
#define PASOS 40
#define FRENO .75
static float2 D1, D2;

void prepara() {
    D1=float2(cos(K(2)), sin(K(2)));
    D2=float2(cos(K(7)), sin(K(7)));
}
static float gC, gF;
static float3 gq;

float3 pez(float3 p, int i) {
    float2 o=p.xy-float2(K(i), K(i+1));
    float2 d=i==0?D1:D2;
    float2 q=float2(dot(o, d), dot(o, float2(-d.y, d.x)))/.96;
    float x=q.x;
    float A=.012+.11*pow(sat(.28-x), 1.6);
    q.y-=-K(i+4)*.0+K(i+4)*x*x*(x<0.?1.:-.35)*1.3+A*sin(K(i+3)+x*6.5);
    return float3(q, (p.z-.15)/.96);
}

float2 uno(float3 q, float ph) {
    float x=q.x;
    float b=length(q-float3(-.05, 0, 0))-.62;
    if(b>.22)return ((float2)(b));
    float s=sat((x+.42)/.78);
    float w=.108*pow(sin(PI*pow(s, .72)*.965+.02), .72)+.012;
    float d=length(float3(x-clamp(x, -.42, .33), q.y, q.z*.95))-w;
    d=max(d, -.05);
    d=smin(d, length(float3(x-.315, q.y, q.z))-.045, .05);
    float3 o=float3(x, abs(q.y), q.z);
    float f=9.;
    float t=-(x+.37);
    float cw=.020+t*.62-t*t*.35;
    float co=max(max(abs(q.y)-cw, -t), t-(.25+.10*sat(abs(q.y)*8.)-.05*ss(.05, .0, abs(q.y))));
    f=max(co, abs(q.z+.01*sin(t*20.))-.007);
    float fl=.25*sin(ph*.5);
    float2 a=mul((o.xy-float2(.15, .075)), rot(-.75+fl));
    float al=max(length(a*float2(1., 1.)-float2(-.02, .10))-.105, -(a.y+.0));
    al=max(al, -.02);
    f=min(f, max(al, abs(q.z+.03)-.006));
    a=mul((o.xy-float2(-.13, .055)), rot(-.95));
    f=min(f, max(length(a-float2(0, .05))-.055, abs(q.z+.03)-.005));
    f=min(f, max(max(abs(q.y)-.007, abs(x+.04)-.15), abs(q.z-.10)-.045*(1.-sat((x+.04)/.15+.5)*.6)));
    return float2(d, f);
}
static float gW;
static int gP;

float map(float3 p) {
    float3 a=pez(p, 0), b=pez(p, 5);
    float2 u=uno(a, K(3)), v=uno(b, K(8));
    bool k=min(u.x, u.y)<min(v.x, v.y);
    float2 w=k?u:v;
    gP=k?0:1;
    gq=k?a:b;
    gC=w.x;
    gF=w.y;
    gW=length(float2(length(p.xy)-1.035, p.z))-.030;
    return min(min(smin(gC, gF, .012)*.96, 9.), gW);
}

Mat mat(float3 p, inout float3 n) {
    float d=map(p);
    if(gW<=d+.0005) {
        float a=atan2(p.y, p.x);
        return made(float3(.55, .85, 1.), 1., float3(.0, .06, .10)*(.6+.4*sin(a*3.+T)), 1.);
    }
    float3 q=gq;
    float m=n3(float3(q.xy*float2(7., 9.)+float(gP)*13.7, 2.5));
    float m2=n3(float3(q.xy*float2(6., 8.)+float(gP)*5.1+40., 7.5));
    float3 bl=float3(.95, .93, .90), ro=float3(.90, .085, .012), ne=float3(.012, .013, .02), or=float3(1.05, .50, .04);
    float3 c;
    if(gP==0) {
        c=lerp(bl, ro, ss(.50, .56, m+.10*ss(.2, .3, q.x)));
    }
    else {
        c=lerp(or, ne, ss(.50, .56, m2));
        c=lerp(c, or, ss(.24, .30, q.x)*.8);
    }
    if(gF<gC) {
        float3 f=gP==0?lerp(bl, ro, .25):lerp(or, ne, .15);
        float ra=sin(atan2(q.y, -(q.x+.30))*60.)*.5+.5;
        float t=-(q.x+.37);
        f*=lerp(1., .72+.36*ra, ss(.03, .01, PX));
        return made(f*.95, .5, f*.10, 0.);
    }
    float fino=ss(.030, .010, PX);
    float4 e=escama(float2(q.y*26., -q.x*20.));
    float lo=ss(.24, .18, q.x);
    c*=lerp(1., lerp(1.08, .62, ss(.55, 1., e.w)), fino*lo);
    float oj=length(float2(q.x-.285, abs(q.y)-.066))-.015;
    c=lerp(c, ((float3)(.01)), ss(.005, -.002, oj));
    return made(c, 1.3, ((float3)(0)), 0.);
}

float4 luces(float2 p, float z) {
    float3 c=((float3)(0));
    float r=length(p);
    if(z>-5.)return ((float4)(0));
    if(r<1.01) {
        float n=n3(float3(p*3.2, T*.45)), m=n3(float3(p*3.2+n*1.5, T*.35+9.));
        float k=pow(1.-abs(m*2.-1.), 9.);
        c+=float3(.25, .55, .70)*k*.16*ss(.25, 1., r);
        if(K(10)<2.) {
            float l=length(p-float2(K(11), K(12)));
            for(int i=0;i<2;i++) {
                float R=K(10)*1.1-float(i)*.16;
                if(R>0.)c+=float3(.6, .85, 1.)*ss(.035, .0, abs(l-R))*exp(-K(10)*2.2)*.6;
            }
        }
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
