// A shark swims around and leaps over the picture.
// K: 0-1 where, 2 heading, 3 tail, 4 mouth, 5 leap, 6 angle, 7 age of the splash, 8 bend.
// Made by `source/vivos/hlsl.py` from `source/vivos/tiburon.glsl`.

#define ZMAX .50
#define PASOS 50
#define FRENO .78
static float2 D;

void prepara() {
    D=float2(cos(K(2)), sin(K(2)));
}
static float gC, gF, gW, gD;
static float3 gq;

float3 suyo(float3 p) {
    float2 o=p.xy-float2(K(0), K(1));
    float2 q=float2(dot(o, D), dot(o, float2(-D.y, D.x)));
    q.y+=q.x*q.x*.40*step(.01, K(8));
    float z=p.z-.08-.10*K(5);
    float x=q.x/1.24;
    z-=(.02+.20*pow(sat(.15-x), 1.5))*sin(K(3)+x*5.);
    return float3(q, z)/1.24;
}

float aleta(float3 q, float2 a, float2 b, float2 c, float g) {
    float2 e0=b-a, e1=c-b, e2=a-c, v0=q.xy-a, v1=q.xy-b, v2=q.xy-c;
    float2 p0=v0-e0*sat(dot(v0, e0)/dot(e0, e0)), p1=v1-e1*sat(dot(v1, e1)/dot(e1, e1)), p2=v2-e2*sat(dot(v2,
        e2)/dot(e2, e2));
    float s=sign(e0.x*e2.y-e0.y*e2.x);
    float2 d=min(min(float2(dot(p0, p0), s*(v0.x*e0.y-v0.y*e0.x)), float2(dot(p1, p1), s*(v1.x*e1.y-v1.y*e1.x))),
        float2(dot(p2, p2), s*(v2.x*e2.y-v2.y*e2.x)));
    float t=-sqrt(d.x)*sign(d.y);
    return length(max(float2(t, abs(q.z)-g), 0.))+min(max(t, abs(q.z)-g), 0.)-.012;
}

float map(float3 p) {
    float3 q=suyo(p);
    gq=q;
    float b=length(q)-.74;
    gW=length(float2(length(p.xy)-1.04+.003*sin(atan2(p.y, p.x)*9.+T*3.), p.z))-.034;
    if(b>.22) {
        gC=gF=b;
        gD=9.;
        return min(b*1.24, gW);
    }
    float x=q.x, s=sat((x+.50)/1.02);
    float w=.145*pow(sin(PI*pow(s, .62)*.97+.03), .85)+.010;
    float3 o=float3(x-clamp(x, -.50, .46), q.y-.02*ss(.2, .5, x), q.z*1.12);
    gC=length(o)-w;
    float ab=K(4);
    float2 m=q.xy-float2(.20, -.035);
    float an=.10+.60*ab;
    float2 mu=mul(m, rot(.30));
    float cu=max(-mu.x, abs(mul(mu, rot(-.0))).y-mu.x*tan(an*.5)-.004);
    if(ab>.02) {
        gC=smax(gC, -cu, .015);
        float2 l=mul(m, rot(an*.5+.30));
    }
    if(ab>.02) {
        float2 P=float2(.16, -.035), v=mul(float2(1, 0), rot(.30+an*.5));
        v=float2(cos(.30+an*.5), -sin(.30+an*.5));
        float3 h=float3(q.xy, abs(q.z));
        float j=cono(h, float3(P+v*.02-float2(0, .03), .030), float3(P+v*.235-float2(0, .014), .012), .040, .022);
        gC=smin(gC, j, .03);
    }
    float t=9.;
    if(ab>.05) {
        float3 h=float3(q.xy, abs(q.z));
        [loop] for(int i=ZERO;i<4;i++) {
            float f=float(i);
            float X=.24-f*.052;
            float2 u=float2(X, X*tan(an*.5)), v=float2(X, -X*tan(an*.5));
            float2x2 R=rot(-.30);
            float2 P=float2(.20, -.035);
            float z=.075-.012*(3.-f)*.6;
            t=min(t, cono(h, float3(P+mul((u+float2(0, .012)), R), z*.9), float3(P+mul((u-float2(-.006, .030)), R), z
                *.9), .013, .001));
            t=min(t, cono(h, float3(P+mul((v-float2(0, .012)), R), z*.85), float3(P+mul((v+float2(.006, .026)), R), z
                *.85), .012, .001));
        }
    }
    gD=t;
    gF=aleta(q, float2(.06, .10), float2(-.13, .33), float2(-.15, .09), .008);
    gF=min(gF, aleta(q, float2(-.42, .02), float2(-.68, .26), float2(-.56, .0), .006));
    gF=min(gF, aleta(q, float2(-.44, .0), float2(-.62, -.17), float2(-.54, .02), .006));
    float3 h=float3(q.xy, abs(q.z));
    h.yz=mul((h.yz-float2(-.05, .07)), rot(-.75));
    gF=min(gF, aleta(h, float2(.14, .02), float2(-.10, -.26), float2(-.03, .02), .007));
    gF=min(gF, aleta(q, float2(-.28, -.05), float2(-.40, -.14), float2(-.38, -.03), .005));
    gC*=1.24;
    gF*=1.24;
    gD*=1.24;
    return min(min(smin(gC, gF, .03), gD), gW);
}

Mat mat(float3 p, inout float3 n) {
    float d=map(p);
    if(gW<=d+.0005) {
        return made(float3(.40, .75, .95), 1., float3(0, .05, .09), 1.);
    }
    if(gD<=d+.0005)return made(float3(.98, .97, .92), 1., ((float3)(.05)), 0.);
    float3 q=gq;
    float3 az=float3(.085, .17, .25), bl=float3(.86, .89, .90);
    float li=q.y+.030+.012*sin(q.x*18.)+.03*ss(.1, .5, q.x);
    float3 c=lerp(bl, az, ss(-.012, .014, li));
    c*=.85+.3*n3(q*18.);
    c=lerp(c, az*.5, ss(.02, .12, q.y)*.5);
    if(gF<gC-.002)c=lerp(az*.9, az*.5, ss(.1, .3, abs(q.y)));
    float g=0.;
    for(int i=0;i<4;i++)g=max(g, ss(.007, .002, abs(q.x-.12-float(i)*.026+q.y*.25))*ss(.06, .045, abs(q.y+.0)));
    c*=1.-.65*g*ss(.05, .02, PX);
    if(K(4)>.02) {
        float2 m=mul((q.xy-float2(.20, -.035)), rot(.30));
        float an=.10+.60*K(4);
        float cu=max(-m.x, abs(m.y)-m.x*tan(an*.5)-.006);
        c=lerp(c, float3(.45, .03, .05), ss(.010, -.004, cu)*ss(.095, .085, abs(q.z)));
    }
    float e=length(q.xy-float2(.315, .050))-.019;
    c=lerp(c, ((float3)(.005)), ss(.005, -.003, e));
    float3 em=((float3)(1.))*ss(.006, .002, length(q.xy-float2(.320, .056)));
    return made(c, 1.2, em, 0.);
}

float4 luces(float2 p, float z) {
    float3 c=((float3)(0));
    float a=0.;
    if(K(7)<1.1) {
        float u=K(7);
        [loop] for(int i=ZERO;i<12;i++) {
            float f=float(i);
            float t=K(6)-.5+h1(f)*.6;
            float2 d=float2(sin(t), cos(t));
            float2 v=d*(.5+h1(f+2.)*.7)+float2(-d.y, d.x)*(h1(f+4.)-.5)*1.1;
            float2 o=d*1.08+v*u-d*u*u*.9;
            float l=length(p-o);
            float r=.030*(1.-u)*(.5+h1(f+7.));
            float k=ss(r+PX, r-PX, l)*step(z, .2);
            c+=float3(.55, .85, 1.)*k;
            a+=k*.9;
        }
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
