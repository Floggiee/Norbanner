// What the living frames are drawn with. In each one, p goes from -1.8 to 1.8,
// up and to the right, and the picture is the circle of radius 1. Its own file
// says `map` (how far a point is from it), `mat` (what it is made of), `luces`
// (its lights) and `prepara` (what does not change from a pixel to another).
// `end.hlsl` goes after all.
// What it is doing is in K: see `src/living.rs`.
// Made by `source/vivos/hlsl.py` from `source/vivos/comun.glsl`.
#pragma warning(disable: 3571 3570 3557 4000 3206)

cbuffer Place : register(b0) {
    // The square it is drawn in, in pixels of the target.
    float2 CORNER;
    float SIDE;
    float T;
    float SOLID;
    float SLICE;
    // Nought, which the compiler does not know: loops stay loops.
    int ZERO;
    // How many looks for each pixel, across and down.
    int LOOKS;
    float4 KS[4];
};

#define PI 3.14159265
#define TAU 6.2831853
#define sat saturate
#define ss smoothstep
#define RANGO 1.8
#define mod(x, y) ((x) - (y) * floor((x) / (y)))

static float PX;

float K(int i) {
    return KS[i >> 2][i & 3];
}

float2x2 rot(float a) {
    float c=cos(a), s=sin(a);
    return float2x2(c, s, -s, c);
}

float h1(float n) {
    return frac(sin(n*127.1+3.7)*43758.5453);
}

float h2(float2 p) {
    p=frac(p*float2(123.34, 456.21));
    p+=dot(p, p+45.32);
    return frac(p.x*p.y);
}

float h3(float3 p) {
    p=frac(p*.3183099+.1);
    p*=17.;
    return frac(p.x*p.y*p.z*(p.x+p.y+p.z));
}

float n3(float3 x) {
    float3 i=floor(x), f=frac(x);
    f=f*f*(3.-2.*f);
    return lerp(lerp(lerp(h3(i), h3(i+float3(1, 0, 0)), f.x), lerp(h3(i+float3(0, 1, 0)), h3(i+float3(1, 1, 0)), f.x),
        f.y), lerp(lerp(h3(i+float3(0, 0, 1)), h3(i+float3(1, 0, 1)), f.x), lerp(h3(i+float3(0, 1, 1)), h3(i+float3(1, 1,
        1)), f.x), f.y), f.z);
}

float smin(float a, float b, float k) {
    float h=max(k-abs(a-b), 0.)/k;
    return min(a, b)-h*h*k*.25;
}

float smax(float a, float b, float k) {
    return -smin(-a, -b, k);
}

float elip(float3 p, float3 r) {
    float a=length(p/r), b=length(p/(r*r));
    return a*(a-1.)/b;
}

float cono(float3 p, float3 a, float3 b, float ra, float rb) {
    float3 v=b-a, w=p-a;
    float h=sat(dot(w, v)/dot(v, v));
    return length(w-v*h)-lerp(ra, rb, h);
}

float conoH(float3 p, float3 a, float3 b, float ra, float rb, out float h) {
    float3 v=b-a, w=p-a;
    h=sat(dot(w, v)/dot(v, v));
    return length(w-v*h)-lerp(ra, rb, h);
}

float toro(float3 p, float R, float r) {
    return length(float2(length(p.xy)-R, p.z))-r;
}

struct Mat {
    float3 c;
    float g;
    float3 e;
    float m;
};

Mat made(float3 c, float g, float3 e, float m) {
    Mat o;
    o.c=c;
    o.g=g;
    o.e=e;
    o.m=m;
    return o;
}

float3 cielo(float3 d) {
    float h=d.y*.5+.5;
    float3 c=lerp(float3(.05, .05, .07), float3(.55, .62, .75), h*h);
    c+=float3(2.6, 2.4, 2.1)*ss(.72, .95, dot(d, normalize(float3(-.5, .7, .6))));
    c+=float3(.5, .7, 1.1)*ss(.80, .97, dot(d, normalize(float3(.9, -.1, .35))));
    return c;
}
static const float3 SOL=float3(-.46, .68, .57);

float3 luzDe(Mat m, float3 n, float ao, float som) {
    float di=sat(dot(n, SOL)), fr=pow(1.-sat(n.z), 3.);
    float3 rf=reflect(float3(0, 0, -1), n);
    float3 luz=float3(1.55, 1.45, 1.30)*di*lerp(.25, 1., som)+lerp(float3(.16, .15, .19), float3(.42, .48, .60), n.y*.5
        +.5)*ao;
    float3 esp=cielo(rf)*lerp(((float3)(.045)), m.c, m.m)*lerp(.3, 1., ao)*(m.m>.5?1.:m.g*3.)*lerp(.5, 1., som);
    float3 borde=float3(.55, .68, .95)*fr*(.30+.35*sat(n.y+.3)+.35*sat(n.x))*ao;
    return m.c*luz*(1.-m.m)+esp+borde*(.16+m.c)*(1.-m.m*.6)+m.e;
}

float4 escama(float2 g) {
    float4 m=float4(0, 0, 0, 1);
    float y=floor(g.y);
    [loop] for(int i=ZERO;i<3;i++) {
        float f=y-float(i)+1.;
        float o=mod(f, 2.)*.5;
        float x=floor(g.x+o);
        float2 q=float2(g.x+o-x-.5, g.y-f+.0);
        float l=length(q*float2(1.25, .72)-float2(0, -.05));
        if(l<.72&&q.y>-.9) {
            m=float4(q, h2(float2(x, f)), l/.72);
            if(i>=0)break;
        }
    }
    return m;
}

float bezH(float3 p, float3 A, float3 B, float3 C, float ra, float rc, out float h) {
    float3 a=B-A, b=A-2.*B+C, c=a*2., d=A-p;
    float kk=1./max(dot(b, b), 1e-5), kx=kk*dot(a, b), ky=kk*(2.*dot(a, a)+dot(d, b))/3., kz=kk*dot(d, a);
    float p1=ky-kx*kx, p3=p1*p1*p1, q=kx*(2.*kx*kx-3.*ky)+kz, hh=q*q+4.*p3;
    if(hh>=0.) {
        hh=sqrt(hh);
        float2 x=(float2(hh, -hh)-q)*.5;
        float2 uv=sign(x)*pow(abs(x), ((float2)(1./3.)));
        h=sat(uv.x+uv.y-kx);
    }
    else {
        float z=sqrt(-p1), v=acos(clamp(q/(p1*z*2.), -1., 1.))/3., m=cos(v), n=sin(v)*1.7320508;
        float2 t=clamp(float2(m+m, -n-m)*z-kx, 0., 1.);
        float3 u=d+(c+b*t.x)*t.x, w=d+(c+b*t.y)*t.y;
        h=dot(u, u)<dot(w, w)?t.x:t.y;
    }
    float3 e=d+(c+b*h)*h;
    return length(e)-lerp(ra, rc, h);
}

float bez(float3 p, float3 A, float3 B, float3 C, float ra, float rc) {
    float h;
    return bezH(p, A, B, C, ra, rc, h);
}

float halo(float l, float k, float R) {
    float w=max(0., 1.-l/R);
    return k/(l+k)*w*w*w;
}

float n1(float x, float s) {
    float i=floor(x), f=frac(x);
    f=f*f*(3.-2.*f);
    return lerp(h1(i+s*17.3), h1(i+1.+s*17.3), f);
}

float quiebro(float x, float s) {
    return (n1(x*3., s)-.5)+(n1(x*8., s+3.)-.5)*.5+(n1(x*21., s+7.)-.5)*.25;
}

float chispazo(float2 p, float2 a, float2 b, float s, float amp) {
    float2 e=b-a;
    float L=length(e)+1e-4;
    e/=L;
    float2 q=p-a;
    float x=dot(q, e), t=x/L;
    if(t<-.15||t>1.15)return 0.;
    float y=dot(q, float2(-e.y, e.x));
    float k=floor(T*16.);
    float S=s+mod(k, 97.)*1.7;
    float am=amp*sqrt(max(0., sin(PI*sat(t))));
    float d=abs(y-quiebro(x*1.7, S)*am);
    d=length(float2(d, max(0., max(-x, x-L))));
    float g=max(0., .011/(d+.007)-.055);
    float d2=abs(y-quiebro(x*1.7, S+40.)*am*1.9);
    g+=max(0., .004/(d2+.007)-.05)*step(0., t)*step(t, 1.)*.7;
    return g*(.7+.5*h1(k+s));
}

float arcoR(float2 p, float u, float w, float R, float s, float amp) {
    float a=atan2(p.x, p.y), t=mod(a-u, TAU)/w;
    if(t>1.)return 0.;
    float k=floor(T*14.);
    float y=length(p)-R;
    float m=sqrt(sin(PI*t));
    float d=abs(y-quiebro(t*w*2.2, s+mod(k, 89.)*1.3)*amp*m);
    return max(0., .010/(d+.006)-.06)*ss(0., .05, t)*ss(1., .95, t)*(.6+.6*h1(k+s*3.));
}

float humo(float2 p, float t) {
    float2x2 MM=float2x2(.80, .60, -.60, .80);
    float2 w=float2(n3(float3(p*.9, t)), n3(float3(mul(p, MM)*.9+5., t+3.)))-.5;
    p=mul(p, MM)+w*1.5;
    float s=0., a=.5;
    [loop] for(int i=ZERO;i<4;i++) {
        s+=a*n3(float3(p, t+float(i)*7.));
        p=mul(p, MM)*2.07+3.1;
        a*=.5;
    }
    return s/.9375;
}
