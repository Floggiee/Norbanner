// What every frame is drawn with. A frame's own file says `frame(p)`, where p
// goes from -1.5 to 1.5 and the picture is the circle of radius 1. This goes
// before it, and `end.hlsl` after.
#pragma warning(disable: 3571)

cbuffer Place : register(b0) {
    // The square it is drawn in, in pixels of the target.
    float2 CORNER;
    float SIDE;
    float T;
    float SOLID;
    // Which of its pictures, for one of `steam.hlsl`.
    float SLICE;
};
Texture2D<float2> NZ : register(t0);
SamplerState SMOOTH : register(s0);

#define PI 3.14159265
#define TAU 6.2831853
#define sat saturate
#define ss smoothstep
#define mod(x, y) ((x) - (y) * floor((x) / (y)))

// Colour and coverage so far, and half a pixel in the units of `p`.
static float3 C;
static float A;
static float PX;

float2 rt(float angle, float2 v) {
    float c = cos(angle), s = sin(angle);
    return float2(c * v.x - s * v.y, s * v.x + c * v.y);
}

float h1(float n) {
    return frac(sin(n*127.1+3.7)*43758.5453);
}
float h2(float2 p) {
    p=frac(p*float2(123.34,456.21));
    p+=dot(p,p+45.32);
    return frac(p.x*p.y);
}
float2 h22(float2 p) {
    float n=h2(p);
    return float2(n,h2(p+n+7.1));
}
float n3(float3 x) {
    float3 i=floor(x),f=frac(x);
    f=f*f*(3.-2.*f);
    float2 u=i.xy+float2(37.,239.)*i.z+f.xy;
    float2 r=NZ.SampleLevel(SMOOTH,(u+.5)/256.,0.).xy;
    return lerp(r.x,r.y,f.z);
}
float fbm(float3 p) {
    float s=0.,a=.5;
    for(int i=0;i<5;i++) {
        s+=a*n3(p);
        p=p*2.03+float3(1.7,9.2,3.1);
        a*=.5;
    }
    return s;
}
float fb3(float3 p) {
    float s=0.,a=.55;
    for(int i=0;i<3;i++) {
        s+=a*n3(p);
        p=p*2.1+float3(1.7,9.2,3.1);
        a*=.5;
    }
    return s;
}
float seg(float2 p,float2 a,float2 b) {
    float2 q=p-a,d=b-a;
    return length(q-d*sat(dot(q,d)/dot(d,d)));
}
void over(float3 c,float a) {
    a=sat(a);
    C=C*(1.-a)+c*a;
    A=A+(1.-A)*a;
}
void glow(float3 e) {
    float k=1.-exp(-max(e.r,max(e.g,e.b))*1.1);
    C+=e*(1.-.35*A);
    A+=(1.-A)*k;
}

// A studio with soft lights and one that moves.
float3 env(float3 d) {
    float t=T*.5;
    float3 c=lerp(float3(.012,.014,.02),float3(.20,.22,.27),ss(-.7,1.,d.y));
    c+=float3(1.9,1.85,1.75)*ss(.45,.75,d.y)*ss(.95,.25,abs(d.x+.15));
    c+=float3(.9,1.,1.2)*ss(.16,.03,abs(d.x-.72))*ss(-.8,.1,d.y);
    c+=float3(1.1,.8,.55)*ss(.12,.02,abs(d.x+.82))*ss(-.9,-.1,d.y)*.7;
    c+=float3(.25,.22,.2)*ss(-.55,-.8,d.y);
    float3 L=normalize(float3(sin(t)*1.1,.55+.35*cos(t*.8),.55));
    return c+float3(1.,.96,.9)*(5.*pow(max(dot(d,L),0.),90.)+.7*pow(max(dot(d,L),0.),9.));
}
float3 refl(float3 n) {
    return reflect(float3(0,0,-1),n);
}
float fres(float3 n) {
    return pow(1.-sat(n.z),5.);
}
float3 metal(float3 n,float3 f0,float ao) {
    float3 r=refl(n);
    float3 e=env(r);
    return e*lerp(f0,float3(1,1,1),fres(n)*.7)*ao;
}

// Every frame is a perfect ring: how far from the middle, the angle and the direction.
static float r,a;
static float2 u;
float ed(float R,float w) {
    return min(sat((w-abs(r-R))/PX+.5),min(1.,2.*w/PX));
}

// A ring round across: `x` goes from -1 to 1.
float3 tor(float R,float w,out float x) {
    x=clamp((r-R)/w,-1.,1.);
    return normalize(float3(u*x,sqrt(max(1.-x*x,0.))+.06));
}

// A line is never thinner than a pixel of the screen.
float fi(float w) {
    return max(w,PX);
}
void hilo(float R,float w,float3 f0) {
    w=fi(w);
    float x=clamp((r-R)/w,-1.,1.)*sat(w/PX-.6);
    float l=.30+.42*sat(dot(u,normalize(float2(-.45,.9)))*.5+.5)+.45*pow(abs(cos(a-.9-T*.25)),14.);
    over(f0*l*(1.-.45*x*x),ed(R,w));
}

// Turned metal: the light opens in fans that spin.
float abanico(float t) {
    return .16+1.25*pow(abs(cos(a-t)),16.)+.55*pow(abs(cos(a+1.15-t*.6)),34.)+.32*pow(abs(cos(a-.7+t*.35)),10.);
}

// The shine of the glass around a tube.
void vidrio(float R,float w,float k) {
    float x;
    float3 n=tor(R,w,x);
    float e=ed(R,w);
    float up=dot(u,normalize(float2(-.45,.9)));
    float h=ss(.17,.0,abs(x-(up>0.?.46:-.46)))*pow(sat(abs(up)),2.5)*(up>0.?1.:.38);
    glow(float3(1.05,1.08,1.15)*h*k*e);
    glow(float3(.75,.85,1.)*pow(abs(x),7.)*(.16+.30*sat(up*.5+.5))*k*e);
}
float dan(float x,float y) {
    return mod(x-y+PI,TAU)-PI;
}

// Small, the edges dim: they would hide the drawing.
float chico() {
    return ss(.012,.024,PX);
}
void filo(float R,float w,float3 f) {
    float3 c0=C;
    float a0=A;
    hilo(R,w,f);
    float k=1.-.62*chico();
    C=lerp(c0,C,k);
    A=lerp(a0,A,k);
}
