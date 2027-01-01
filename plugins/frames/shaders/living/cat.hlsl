// A cat walks on the rim.
// K: 0-1 where, 2 heading, 3 step, 4 sitting, 5 in the air, 6 turn of the head, 7 head up, 8 tail, 9 blink, 10 crouched, 11 walking.
// Made by `source/vivos/hlsl.py` from `source/vivos/gato.glsl`.

#define ZMAX .42
#define PASOS 46
#define FRENO .9
#define E 1.02
static float3 JC, JP, JN, JH, PF[4], RF[4], CF[4], TL[7];
static float2x2 HY, HP;
static float2 DE;
static float OR;

void prepara() {
    DE=float2(cos(K(2)), sin(K(2)));
    float s=K(4), a=K(5), g=K(10), w=K(11), f=K(3);
    float bob=.010*sin(f*2.)*w;
    JP=lerp(float3(-.20, .325-g*.10+bob, 0), float3(-.13, .125, 0), s);
    JC=lerp(float3(.17, .335-g*.05-bob, 0), float3(.085, .315, 0), s);
    JP+=a*float3(-.03, -.02, 0);
    JC+=a*float3(.04, .05, 0);
    JN=JC+lerp(float3(.10, .085, 0), float3(.045, .13, 0), s);
    JH=JN+lerp(float3(.055, .055, 0), float3(.035, .055, 0), s)+float3(0, K(7)*.02, 0);
    for(int i=0;i<4;i++) {
        float d=i<2?1.:-1., z=(i%2==0)?.058:-.058;
        float ph=f+(i%2==0?0.:PI)+(i<2?0.:1.25);
        float c=cos(ph), u=max(0., sin(ph));
        float3 h=(i<2?JC+float3(.01, -.02, 0):JP+float3(-.01, -.01, 0))+float3(0, 0, z);
        float3 foot=float3((i<2?.18:-.20)+c*.105*w, .024+u*.055*w, z*1.05);
        float3 sf=i<2?float3(.125, .024, z*.9):float3(.045, .024, z*1.9);
        foot=lerp(foot, sf, s);
        float3 af=i<2?float3(.46, .33+z*.5, z):float3(-.50, .13+z*.5, z);
        foot=lerp(foot, af, a);
        float3 m=(h+foot)*.5;
        float L=length(h-foot);
        float q=i<2?-1.:1.;
        m.x+=q*sqrt(max(0., .0225+.0*L-L*L*.22))*.75*(1.-a);
        if(i>=2)m=lerp(m, float3(.03, .155, z*1.9), s);
        RF[i]=h;
        CF[i]=m;
        PF[i]=foot;
    }
    float3 t=JP+float3(-.085, .035, 0);
    float an=lerp(2.55, 3.25, s)-a*.0+.25*a;
    TL[0]=t;
    for(int i=1;i<7;i++) {
        float k=float(i)/6.;
        an+=lerp(-.34+.42*sin(T*2.1+K(8)-k*2.6)*k, .50*(1.-k*.6)*-1., s)*lerp(1., .3, a);
        float zz=s*.05*float(i);
        t+=float3(cos(an), sin(an), 0)*.078+float3(0, 0, lerp(.012*sin(T*1.7-k*3.), .026, s));
        if(s>.5)t.y=max(t.y, .045);
        TL[i]=t;
    }
    HY=rot(K(6));
    HP=rot(K(7)*.25);
    OR=.5+.5*sin(T*.9);
}

float3 suyo(float3 p) {
    float2 q=p.xy-float2(K(0), K(1));
    q=float2(dot(q, DE), dot(q, float2(-DE.y, DE.x)));
    q.y+=q.x*q.x/(2.*1.10)*(1.-K(5));
    return float3(q, p.z-.02)/E;
}

float3 aCabeza(float3 q) {
    q-=JH;
    q.xy=mul(HP, q.xy);
    q.xz=mul(q.xz, HY);
    return q;
}

float cabeza(float3 h) {
    float d=elip(h, float3(.108, .098, .100));
    d=smin(d, elip(h-float3(.082, -.026, 0), float3(.052, .040, .050)), .045);
    d=smin(d, elip(h-float3(.03, -.03, 0), float3(.085, .062, .098)), .03);
    float3 o=float3(h.xy, abs(h.z));
    float e=cono(o, float3(-.012, .060, .052), float3(-.020, .158, .078), .044, .006);
    e=max(e, -(cono(o, float3(.040, .085, .062), float3(.012, .150, .082), .026, .002)));
    return smin(d, e, .018);
}

float cuerpo(float3 q) {
    float d=cono(q, JP, JC, .112, .108);
    d=smin(d, elip(q-JP-float3(.0, -.005, 0), float3(.130, .128, .098)), .06);
    d=smin(d, cono(q, JC, JN, .100, .066), .07);
    return d;
}

float patas(float3 q) {
    float d=9.;
    [loop] for(int i=ZERO;i<4;i++) {
        float a=cono(q, RF[i], CF[i], i<2?.050:.068, .036), b=cono(q, CF[i], PF[i], .036, .026);
        a=smin(a, b, .03);
        b=elip(q-PF[i]-float3(.016, -.002, 0), float3(.040, .026, .030));
        d=min(d, smin(a, b, .02));
    }
    return d;
}

float cola(float3 q) {
    float d=9.;
    [loop] for(int i=ZERO;i<6;i++)d=min(d, cono(q, TL[i], TL[i+1], .034-.002*float(i), .032-.002*float(i)));
    return d;
}

float aro(float3 p) {
    return length(max(abs(float2(length(p.xy)-1.045, p.z))-float2(.018, .04), 0.))-.022;
}
static float gCu, gCo, gCa, gAr, gGa;

float gato(float3 p) {
    float3 q=suyo(p);
    float b=length(q-float3(0, .3, 0))-.72;
    if(b>.10) {
        gCu=gCo=gCa=b;
        return b*E;
    }
    gCu=smin(cuerpo(q), patas(q), .035);
    gCo=cola(q);
    gCa=cabeza(aCabeza(q));
    return smin(smin(gCu, gCo, .03), gCa, .035)*E;
}

float map(float3 p) {
    gGa=gato(p);
    gAr=aro(p);
    return min(gGa, gAr);
}

Mat mat(float3 p, inout float3 n) {
    map(p);
    if(gAr<gGa)return made(float3(1.25, .80, .36), 1., float3(.16, .09, .03), 1.);
    float3 q=suyo(p), h=aCabeza(q);
    float ca=gCa, cu=gCu, co=gCo;
    float3 na=float3(.93, .36, .085), cr=float3(.98, .88, .74), os=float3(.50, .13, .025);
    float3 c=na;
    float ru=n3(q*46.);
    if(ca<cu&&ca<co) {
        c=lerp(c, cr, ss(.0, .045, h.x-.040-max(0., h.y+.01)*1.6)*ss(.02, -.01, h.y-.012));
        c=lerp(c, cr, ss(-.03, -.06, h.y));
        float r=ss(.35, .75, sin(h.z*88.)*.5+.5)*ss(.018, .045, h.y)*ss(.10, .05, abs(h.z));
        c=lerp(c, os, r*.75*ss(-.05, .02, h.x));
        c=lerp(c, float3(.95, .45, .42), ss(.012, .0, length(h-float3(.132, -.012, 0))-.012));
        float3 o=float3(h.xy, abs(h.z));
        float e=length((o-float3(.083, .014, .045))/float3(1., lerp(1., .15, K(9)), 1.))-.0235;
        float3 oj=((float3)(0));
        if(e<.0) {
            float pu=length(float2((o.z-.045)*2.2, o.y-.014))-.016;
            oj=lerp(((float3)(.02)), float3(.35, 1.05, .35), ss(-.002, .004, pu));
            oj+=((float3)(1.5))*ss(.007, .003, length(o-float3(.10, .023, .052))-.003);
            return made(((float3)(.02)), .9, oj, 0.);
        }
        c=lerp(c, os*.35, ss(.007, .0, e)*.8);
        float3 i=o-float3(.040, .085, .062);
        if(h.y>.075&&h.x>.0)c=lerp(c, float3(.95, .52, .45), ss(.03, .0, abs(i.z-.008))*.7);
    }
    else if(co<cu) {
        float k=length(q-JP);
        c=lerp(c, os, ss(.45, .65, sin(k*52.)*.5+.5)*.8);
        c=lerp(c, cr, ss(.05, .0, length(q-TL[6])-.03));
    }
    else {
        float l=dot(q-JP, normalize(JC-JP));
        float up=ss(-.03, .07, q.y-lerp(JP.y, JC.y, sat(l*3.)));
        c=lerp(c, os, ss(.50, .74, sin(l*50.+sin(q.y*30.)*.9)*.5+.5)*up*.78);
        c=lerp(c, cr, ss(.02, -.06, q.y-lerp(JP.y, JC.y, sat(l*3.)))*ss(.2, .26, q.y)*.8);
        c=lerp(c, cr, ss(.075, .05, q.y));
        c=lerp(c, cr, ss(.07, .02, length(q-JC-float3(.09, -.0, 0)))*.9);
    }
    n=normalize(n+(float3(n3(q*70.), n3(q*70.+9.), n3(q*70.+19.))-.5)*.35*ss(.02, .006, PX));
    return made(c*(.86+.28*ru), .12, c*.05*pow(1.-sat(n.z), 2.), 0.);
}

float4 luces(float2 p, float z) {
    float3 c=((float3)(0));
    float r=length(p);
    float s=mod(atan2(p.x, p.y)-T*.9, TAU)/TAU;
    float d=abs(r-1.045);
    c+=float3(1.5, .85, .25)*pow(s, 10.)*ss(1., .975, s)*halo(d, .018, .13)*1.1*step(z, .12);
    [loop] for(int i=ZERO;i<12;i++) {
        float f=float(i), u=frac(T*.55+f*.0833);
        float2 o=float2(K(0), K(1))-DE*(.12+u*.75*(.4+K(5)))+float2(-DE.y, DE.x)*(.10+.30*(h1(f+3.)-.3)+.25*u);
        float l=dot(p-o, p-o);
        c+=float3(1.9, 1.1, .35)*halo(sqrt(l), .012, .06)*1.2*(1.-u)*ss(0., .1, u)*(.45*K(11)+1.1*K(5))*step(z, -5.);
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
