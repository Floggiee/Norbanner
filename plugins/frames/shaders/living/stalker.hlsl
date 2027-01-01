// Somebody looks from behind the picture, each time with another mask.
// K: 0 angle, 1 how much shows, 2 tilt, 3 turn, 4 mask, 5 the knife's heading, 6-7 the fist, 8 age of the crack, 9-10 where, 11 whether the knife shows.
// Made by `source/vivos/hlsl.py` from `source/vivos/acecho.glsl`.

#define ZMAX .70
#define PASOS 48
#define FRENO .82
static float3 CC;
static float2x2 RL, RG;
static float2 DK;
static int MA;
static float2 UR, TR;

void prepara() {
    float a=K(0);
    UR=float2(sin(a), cos(a));
    TR=float2(UR.y, -UR.x);
    float r=lerp(.52, 1.245, K(1));
    CC=float3(UR*r, -.20);
    RL=rot(-K(2));
    RG=rot(K(3));
    DK=float2(cos(K(5)), sin(K(5)));
    MA=int(K(4)+.5);
}

float3 suyo(float3 p) {
    float3 q=p-CC;
    q.xy=mul(q.xy, RL);
    q.xz=mul(q.xz, RG);
    return q/1.06;
}
static float gF, gH, gK, gP, gR, gG;
static float3 gq;

float map(float3 p) {
    gR=length(float2(length(p.xy)-1.04, p.z))-.032;
    gF=gH=gK=gP=gG=9.;
    float3 q=suyo(p);
    gq=q;
    float b=length(q)-.52;
    if(b<.25) {
        float3 o=float3(abs(q.x), q.yz);
        float d=elip(q-float3(0, .02, .02), float3(.265, .345, .27));
        d=smin(d, elip(q-float3(0, -.20, .07), float3(.165, .16, .18)), .10);
        if(MA==0) {
            d=smin(d, cono(o, float3(0, .07, .275), float3(0, -.045, .325), .026, .040), .04);
            d=smin(d, elip(o-float3(.11, .105, .235), float3(.11, .030, .045)), .04);
            d=smin(d, elip(o-float3(.125, -.06, .215), float3(.07, .06, .05)), .05);
            d=smin(d, elip(q-float3(0, -.150, .262), float3(.070, .024, .030)), .02);
        }
        else if(MA==1) {
            d=smin(d, cono(o, float3(0, .10, .285), float3(0, -.03, .305), .018, .026), .06);
            d=max(d, -(length(float2(o.y-.015, o.x*0.))-.0)*0.-9.);
        }
        else {
            d+=.007*sin(q.y*26.+sin(q.x*13.)*1.6)*ss(.0, .2, q.z)*ss(.0, .16, abs(q.y-.03))+.006*sin(q.x
                *19.+2.*sin(q.y*11.))*sin(q.y*15.+1.);
            d=smin(d, elip(q-float3(0, -.33, .02), float3(.19, .07, .17)), .05);
        }
        float3 e=o-float3(.105, .045, .285);
        e.xy=mul(e.xy, rot(MA==0?.10:-.12));
        float oj=elip(e, float3(.064, MA==0?.036:.046, .11));
        d=smax(d, -oj, .014);
        gF=d;
        if(MA==0) {
            float me=.5+.5*sin(q.x*46.+q.y*9.+2.2*sin(q.y*9.+q.x*5.)+q.z*12.);
            gH=elip(q-float3(0, .085, -.07), float3(.285, .325, .285))-.016*me;
            gH=smin(gH, elip(o-float3(.235, -.06, -.08), float3(.065, .20, .15))-.02*me, .06);
            gH=smax(gH, q.z-.11-.16*ss(.20, .36, q.y)-.035*me, .03);
        }
        else if(MA==1) {
            gH=max(abs(elip(q-float3(0, .02, .0), float3(.285, .36, .29)))-.006, min(abs(q.y-.10)-.018,
                abs(q.x)-.018));
            gH=max(gH, -.02-q.y);
        }
        gF*=1.06;
        gH*=1.06;
    }
    else gF=b;
     {
        float3 s=p-float3(CC.xy-UR*.0, -.34);
        s.xy=mul(s.xy, RL);
        float3 o=float3(abs(s.x), s.yz);
        gP=smin(cono(s, float3(0, -.20, .02), float3(0, -.46, 0), .13, .17), cono(o, float3(.08, -.42, 0), float3(.33, -.53,
            -.02), .14, .14), .08);
        float3 B=float3(mul((float2(CC.x*.55, -.62)-CC.xy), RL), -.06);
        gP=smin(gP, cono(s, float3(.30, -.55, -.03), B, .16, .24), .06);
        gP=smin(gP, cono(s, float3(-.30, -.55, -.03), B, .16, .24), .06);
        gP=min(gP, cono(o, float3(.16, -.24, .10), float3(.07, -.50, .17), .045, .03));
    }
    if(K(11)>.02) {
        float3 k=p-float3(K(6), K(7), .20);
        float2 u=float2(dot(k.xy, DK), dot(k.xy, float2(-DK.y, DK.x)));
        k=float3(u, k.z);
        float L=.74;
        float x=k.x-.07;
        float lo=.062*sqrt(sat(1.-pow(sat(x/L), 3.)));
        float bl=max(max(-x, x-L), max(k.y-.050, -k.y-lo));
        bl=max(bl, abs(k.z)-.004-.014*sat((k.y+lo)/.08));
        gK=bl*.85;
        float pu=max(abs(k.x+.10)-.17, length(k.yz*float2(1., 1.3))-.045);
        gG=min(gG, pu);
        [loop] for(int i=ZERO;i<4;i++) {
            float f=float(i);
            gP=min(gP, cono(k, float3(-.20+f*.062, .050, -.02), float3(-.20+f*.062, -.030, .060), .036, .030));
        }
        gP=smin(gP, elip(k-float3(-.12, .07, -.03), float3(.15, .07, .07)), .03);
        gP=smin(gP, cono(k, float3(-.14, .10, -.06), float3(-.34, .42, -.34), .075, .10), .05);
    }
    return min(min(min(gF, gH), min(gK, gG)), min(gP, gR));
}

Mat mat(float3 p, inout float3 n) {
    float d=map(p);
    float u=n3(p*9.)*.6+n3(p*24.)*.4;
    if(gR<=d+.0005)return made(float3(.20, .19, .20)*(.7+.5*u), 1., ((float3)(0)), .9);
    if(gK<=d+.0005) {
        float sa=ss(.50, .56, n3(float3(p.xy*8., 2.)));
        float3 c=lerp(float3(.88, .90, .94), float3(.20, .004, .006), sa);
        return made(c, 1., ((float3)(.02))*(1.-sa), .9*(1.-sa));
    }
    if(gG<=d+.0005)return made(float3(.10, .055, .03), .9, ((float3)(0)), 0.);
    if(gP<=d+.0005)return made(float3(.030, .032, .040)*(.7+.6*u), .35, ((float3)(0)), 0.);
    float3 q=gq, o=float3(abs(q.x), q.yz);
    float fi=n3(q*70.);
    if(gH<gF) {
        if(MA==0) {
            float w=q.x*46.+q.y*9.+2.2*sin(q.y*9.+q.x*5.)+q.z*12., me=.5+.3*sin(w)+.2*sin(w*2.7+1.);
            return made(float3(.060, .036, .022)*(.35+me*1.1), .8, ((float3)(0)), 0.);
        }
        return made(float3(.07, .045, .03), .6, ((float3)(0)), 0.);
    }
    float3 e=o-float3(.105, .045, .285);
    e.xy=mul(e.xy, rot(MA==0?.10:-.12));
    float oj=length(e.xy/float2(.064, MA==0?.036:.046));
    float en=ss(1.12, .92, oj)*step(.05, q.z);
    float3 c, em=((float3)(0));
    float mu=n3(q*6.)*.6+n3(q*17.)*.4;
    if(MA==0) {
        c=float3(.84, .82, .77)*(.80+.28*mu);
        c*=lerp(1., .55, ss(1.9, 1.0, oj));
        c*=lerp(1., .45, ss(.010, .0, abs(q.y+.150+.10*q.x*q.x))*ss(.075, .06, o.x)*step(0., q.z));
        float g=abs(q.x-.105-.016*asin(sin(q.y*34.))-.02*sin(q.y*13.))-.001;
        c*=lerp(1., .25, ss(.006, .0, g)*ss(.02, .10, q.y)*.9);
    }
    else if(MA==1) {
        c=float3(.80, .74, .60)*(.66+.50*mu);
        float2 g=float2(q.x*13., q.y*13.);
        g.x+=mod(floor(g.y), 2.)*.5;
        float2 f=frac(g)-.5;
        float2 cn=(floor(g)+.5);
        float zo=step(.20, length(float2(q.x, (q.y-.045)*1.7)-float2(sign(q.x)*.105, 0))+.085)
            *step(length(float2(q.x*1.05, (q.y+.01)*.82)), .215);
        c=lerp(c, ((float3)(.012)), ss(.20, .14, length(f))*zo*step(0., q.z));
        float pi=max(abs(q.x)-.030+.10*(q.y-.14), abs(q.y-.235)-.060);
        c=lerp(c, float3(.05, .16, .15), ss(.008, -.004, pi)*ss(.28, .5, u+.1));
        c=lerp(c, float3(.30, .12, .05), ss(.56, .72, u)*.7);
        c*=lerp(1., .5, ss(.008, .0, abs(length(float2(q.x/.235, (q.y-.0)/.315))-1.)*.2));
    }
    else {
        float te=(sin(q.x*95.)*.5+.5)*(sin(q.y*95.)*.5+.5);
        c=float3(.50, .38, .23)*(.60+.55*mu)*lerp(1., .72+.5*te, ss(.012, .004, PX));
        float bo=abs(q.y+.155-.35*q.x*q.x*1.6);
        float pu=abs(frac(q.x*24.)-.5)/24.;
        float on=ss(.155, .145, o.x)*step(0., q.z);
        c=lerp(c, ((float3)(.015)), ss(.013, .005, bo)*on);
        c=lerp(c, ((float3)(.02)), ss(.0075, .003, pu)*ss(.044, .036, bo)*on);
        c=lerp(c, ((float3)(.02)), ss(.006, .001, abs(q.x-.03*sin(q.y*9.)))*step(.11, q.y)*ss(.3, .28, q.y)*.9);
        c=lerp(c, float3(.22, .015, .01), ss(.54, .70, n3(q*5.+3.))*.8);
    }
    c=lerp(c, ((float3)(.004)), en);
    float pup=length((o.xy-float2(.105, .045)))-.0085;
    em=(MA==2?float3(1.9, .12, .04):float3(.75, .80, .85))*ss(.005, -.003, pup)*en*(MA==2?1.:.55);
    return made(c, MA==2?.1:.7, em, 0.);
}

float4 luces(float2 p, float z) {
    float3 c=((float3)(0));
    float a=0., r=length(p);
    if(z<-5.) {
        float h=humo(p*1.7+float2(T*.14, 0), T*.10);
        float ni=ss(.34, .82, h)*ss(1.66, 1.0, r)*ss(1.3, -.9, p.y);
        ni*=r<1.?ss(.6, 1., r)*.35:1.;
        c+=float3(.16, .20, .23)*ni;
        a=max(a, ni*.5);
    }
    if(K(8)<3.2&&r<1.&&z<.05) {
        float2 q=p-float2(K(9), K(10));
        float l=length(q), t=atan2(q.y, q.x);
        float R=1.25*(1.-exp(-K(8)*16.));
        float k=9.;
        [loop] for(int i=ZERO;i<9;i++) {
            float f=float(i);
            float an=f/9.*TAU+(h1(f+2.)-.5)*.5;
            float da=mod(t-an+PI, TAU)-PI;
            float w=abs(sin(da)*l+quiebro(l*3., f)*.10*l)/max(.3, 1.);
            if(cos(da)>0.&&l<R*(.45+.55*h1(f+7.)))k=min(k, w);
        }
        [loop] for(int i=ZERO;i<3;i++) {
            float ra=.16+.22*float(i);
            float s=abs(l-ra*(1.+.16*quiebro(t*1.6, float(i)+30.)));
            if(l<R*.8&&h1(floor(t*1.43)+float(i)*9.)>.40)k=min(k, s);
        }
        float v=ss(3.2, 2.0, K(8));
        c+=float3(.85, .95, 1.05)*ss(.009+PX*.6, .001, k)*v*.9;
        a=max(a, ss(.016+PX, .002, k)*v*.55);
        c+=((float3)(1.3))*halo(l, .05, .35)*exp(-K(8)*6.);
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
