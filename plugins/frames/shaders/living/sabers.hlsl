// Two swords of light.
// K: 0-2 x, y and heading of one, 3-5 of the other, 6 clash, 7-8 where, 9-10 how fast each turns, 11 length.
// Made by `source/vivos/hlsl.py` from `source/vivos/sables.glsl`.

#define ZMAX .5
#define PASOS 34
#define FRENO .95
static float2 D1, D2;

void prepara() {
    D1=float2(cos(K(2)), sin(K(2)));
    D2=float2(cos(K(5)), sin(K(5)));
}
static float gR;
static float3 gq;
static int gM;

float puno(float3 q, float t) {
    float l=length(q.yz);
    float d=max(l-.040-.006*ss(-.2, .2, sin(q.x*120.))*step(q.x, -.13), abs(q.x+.17)-.17);
    d=min(d, max(l-.056, abs(q.x+.015)-.022));
    d=min(d, max(l-.050, abs(q.x+.345)-.022));
    d=min(d, max(length(float2(q.x+.10, q.y))-.020, abs(q.z-.035)-.02));
    if(t>.5)d=min(d, length(float2(length(q.xy-float2(-.015, 0))-.0, q.z))*0.+max(abs(q.x+.015)-.012,
        abs(abs(q.y)-.085)-.030+max(0., abs(q.z)-.02)));
    return d;
}

float map(float3 p) {
    float2 o=p.xy-float2(K(0), K(1));
    float3 a=float3(dot(o, D1), dot(o, float2(-D1.y, D1.x)), p.z-.17);
    o=p.xy-float2(K(3), K(4));
    float3 b=float3(dot(o, D2), dot(o, float2(-D2.y, D2.x)), p.z-.26);
    float u=puno(a/1.15, 0.)*1.15, v=puno(b/1.15, 1.)*1.15;
    gR=length(float2(length(p.xy)-1.045, p.z))-.030;
    float d=min(min(u, v), gR);
    gM=d==gR?0:d==u?1:2;
    gq=(gM==1?a:b)/1.15;
    return d;
}
static float3 AZ=float3(.10, .45, 2.2), RO=float3(2.3, .07, .05);

Mat mat(float3 p, inout float3 n) {
    map(p);
    float2 q=p.xy;
    float2 e1=q-float2(K(0), K(1)), e2=q-float2(K(3), K(4));
    float a=length(e1-D1*clamp(dot(e1, D1), 0., K(11))), b=length(e2-D2*clamp(dot(e2, D2), 0., K(11)));
    float3 l=AZ*.05/(a*a+.05)+RO*.05/(b*b+.05);
    if(gM==0)return made(float3(.34, .35, .40), 1., l*.38*(.4+.6*sat(n.z)), 1.);
    float3 c=float3(.72, .74, .78);
    if(gq.x<-.13)c=float3(.10, .10, .12);
    if(abs(gq.x+.015)<.024||abs(gq.x+.345)<.024)c=gM==1?float3(.85, .87, .9):float3(.75, .50, .22);
    float3 e=l*.10;
    if(length(float2(gq.x+.10, gq.y))<.018&&gq.z>.04)e+=(gM==1?AZ:RO)*.8;
    return made(c, 1., e, .9);
}

float3 hoja(float2 p, float2 o, float2 d, float3 c, float w) {
    float2 q=p-o;
    float x=dot(q, d), y=dot(q, float2(-d.y, d.x)), L=K(11);
    float t=clamp(x, .02, L);
    float l=length(float2(x-t, y));
    float fl=1.+.06*sin(T*57.)+.05*sin(T*91.+x*9.);
    float3 s=c*(halo(l, .020, .34)*.85+halo(l, .05, .14)*.5)*fl;
    s+=((float3)(3.2))*ss(.030+PX, .012, l)*step(-.01, x);
    float r=length(q), an=atan2(y, x);
    float g=-w*.085;
    if(abs(g)>.03&&r<L+.02&&r>.1) {
        float k=an/g;
        if(k>0.&&k<1.)s+=c*(1.-k)*(1.-k)*.75*ss(.1, L*.7, r)*ss(L+.02, L-.04, r);
    }
    return s;
}

float4 luces(float2 p, float z) {
    float3 c=((float3)(0));
    float r=length(p);
    float h1_=step(z, .24);
    c+=hoja(p, float2(K(0), K(1)), D1, AZ, K(9))*step(z, .30)+hoja(p, float2(K(3), K(4)), D2, RO, K(10));
    if(K(6)>.01) {
        float2 q=p-float2(K(7), K(8));
        float l=length(q), f=K(6);
        c+=float3(2.4, 2.2, 2.6)*halo(l, .07*f, .62)*f*1.3;
        c+=float3(1.6, 1.5, 2.)*f*f*halo(abs(q.y), .008, .10)*pow(ss(.80, .0, abs(q.x)), 2.)*.9;
        float u=1.-f;
        [loop] for(int i=ZERO;i<16;i++) {
            float k=float(i);
            float a=h1(k+floor(K(7)*40.))*TAU;
            float2 v=float2(cos(a), sin(a)+.3)*(.5+1.1*h1(k+5.));
            float2 o=v*u*1.1-float2(0, 1.3*u*u);
            float2 d=normalize(v-float2(0, 2.4*u));
            float2 w=q-o;
            float y=abs(dot(w, float2(-d.y, d.x))), x=abs(dot(w, d));
            c+=float3(2.6, 1.7, .8)*halo(y, .006, .03)*ss(.08, .0, x)*1.2*f;
        }
    }
    float a=max(c.r, max(c.g, c.b));
    return float4(c, a*.6);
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
