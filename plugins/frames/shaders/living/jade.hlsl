// A jade dragon curls around the picture.
// K: 0 angle of its head, 1 wave, 2 mouth, 3 fire, 4 turn towards you, 5 blink.
// Made by `source/vivos/hlsl.py` from `source/vivos/jade.glsl`.

#define ZMAX .62
#define PASOS 64
#define FRENO .66
#define LARGO 5.25
static float3 HC, F, U;
static float2x2 GY;
static float3 P1[10];

float2 eje(float b) {
    float k=ss(.0, .55, b);
    return float2(1.13+.115*sin(b*3.-K(1)*1.)*k+.05*(1.-k), .15*sin(b*2.-K(1)*.7+.8)*k+.16*(1.-k));
}

float3 lugar(float b) {
    float2 e=eje(b);
    float t=K(0)-b;
    return float3(sin(t)*e.x, cos(t)*e.x, e.y);
}

float ancho(float b) {
    return lerp(.098, .128, ss(.0, .9, b))*pow(sat(1.-b/LARGO), .55)+.010;
}
static const float3 HA[5]={float3(-.02, .07, .055), float3(-.06, .03, .06), float3(-.06, -.03, .07), float3(-.04, -.07,
    .05), float3(.30, .0, .05)};
static const float3 HB[5]={float3(-.20, .15, .10), float3(-.22, .06, .13), float3(-.20, -.06, .15), float3(-.14, -.15,
    .10), float3(.36, -.16, .20)};
static const float3 HC2[5]={float3(-.40, .36, .15), float3(-.40, .05, .14), float3(-.36, -.07, .18), float3(-.27, -.17,
    .12), float3(.06, -.24, .28)};
static const float3 HS[5]={float3(0, .030, .006), float3(.015, .045, .004), float3(.015, .042, .004), float3(.012, .036,
    .004), float3(.03, .012, .005)};

void prepara() {
    float t=K(0)+.10;
    F=float3(cos(t), -sin(t), 0);
    U=float3(sin(t), cos(t), 0);
    HC=lugar(-.02)+F*.10+U*.055+float3(0, 0, .05);
    GY=rot(-K(4));
    for(int i=0;i<2;i++) {
        float b=i==0?1.0:3.0;
        float3 c=lugar(b);
        c.z=max(c.z, .0);
        float a=K(0)-b;
        float3 f=float3(cos(a), -sin(a), 0), u=float3(sin(a), cos(a), 0);
        float m=.05*sin(K(1)*2.+b);
        P1[i*5]=c+float3(0, 0, .05);
        P1[i*5+1]=c-u*.13-f*.13+float3(0, 0, .13);
        P1[i*5+2]=c-u*.26+f*(.02+m)+float3(0, 0, .09);
        P1[i*5+3]=f;
        P1[i*5+4]=u;
    }
}

float3 aCab(float3 p) {
    float3 q=p-HC;
    q=float3(dot(q, F), dot(q, U), q.z);
    q.xz=mul(q.xz, GY);
    return q/1.18;
}
static float gB, gA, gH, gG, gL, gJ;
static float3 gq;

float map(float3 p) {
    float r=length(p.xy);
    float b=mod(K(0)-atan2(p.x, p.y), TAU);
    if(b>TAU-.5)b-=TAU;
    float bb=clamp(b, -.02, LARGO);
    float2 e=eje(bb);
    float2 w=float2(r-e.x, p.z-e.y);
    float an=ancho(bb);
    float fu=(b-bb)*r;
    float l=length(float3(w, fu));
    gB=l-an;
    gq=float3(b, w);
    float sie=frac(b*8.);
    float al=(an*.55+.045)*(1.-sie*.75)*ss(.25, .6, b);
    float2 v=w;
    gA=max(max(abs(v.y)-.016*(1.3-sat((v.x-an)/al)), v.x-an-al), -v.x)+abs(fu);
    gL=9.;
    gG=9.;
    [loop] for(int i=ZERO;i<2;i++) {
        float3 a=P1[i*5], c=P1[i*5+1], d=P1[i*5+2], f=P1[i*5+3], u=P1[i*5+4];
        if(length(p-c)>.5)continue;
        gL=min(gL, smin(cono(p, a, c, .075, .045), cono(p, c, d, .045, .030), .03));
        float3 q=p-d;
        q=float3(dot(q, f), dot(q, u), q.z);
        gL=smin(gL, length(q)-.045, .02);
        q.x=q.x;
        [loop] for(int j=ZERO;j<3;j++) {
            float s=float(j)-1.;
             {
                float3 m=float3(.085, -.03+s*.065, .045);
                gG=min(gG, min(cono(q, float3(.02, -.01, 0), m, .022, .018), cono(q, m, float3(.10, -.11+s*.085, -.005),
                    .018, .003)));
            }
        }
    }
    float3 h=aCab(p);
    float lej=length(h-float3(.08, .05, 0))-.62;
    gH=lej;
    gJ=lej;
    if(lej<.10) {
        float3 o=float3(h.xy, abs(h.z));
        float d=elip(h, float3(.135, .098, .098));
        d=smin(d, cono(o, float3(.08, .0, 0), float3(.30, -.005, 0), .078, .050), .05);
        d=smin(d, elip(o-float3(.315, .018, .022), float3(.048, .040, .040)), .03);
        d=smin(d, cono(o, float3(.15, .055, .055), float3(-.02, .095, .082), .022, .032), .025);
        d=smin(d, elip(o-float3(.0, -.035, .07), float3(.09, .06, .05)), .03);
        float c=K(2)*.62;
        float3 j=o-float3(-.01, -.05, 0);
        j.xy=mul(j.xy, rot(c));
        float m=cono(j, float3(.02, -.012, 0), float3(.265, -.005, 0), .052, .030);
        m=smin(m, cono(j, float3(.20, -.02, 0), float3(.20, -.10, 0), .022, .004), .02);
        gH=smin(d, m, .022);
        gH=smax(gH, -(length((o-float3(.340, .030, .034)))-.014), .01);
        float t=9.;
        [loop] for(int i=ZERO;i<3;i++) {
            float f=float(i);
            t=min(t, cono(o, float3(.30-f*.065, -.030, .030+f*.008), float3(.305-f*.065, -.085+f*.014, .032+f*.008),
                .013, .002));
        }
        gG=min(gG, t*1.18);
        float s=sin(T*2.3+h.x*6.), me=9., k=cono(o, float3(-.19, .17, .095), float3(-.17, .31, .13), .018, .004);
        [loop] for(int i=ZERO;i<5;i++) {
            float3 g=float3(0, 1, 0)*s;
            float v=bez(o, HA[i], HB[i]+g*HS[i].x, HC2[i]+g*HS[i].x*1.6, HS[i].y, HS[i].z);
            if(i==0)k=min(k, v);
            else me=min(me, v);
        }
        gG=min(gG, k*1.18);
        gJ=me*1.18;
        gH*=1.18;
    }
    return min(smin(smin(gB, gH, .05), gL, .03), min(min(gA*.8, gG), gJ));
}

Mat mat(float3 p, inout float3 n) {
    float d=map(p);
    float3 h=aCab(p);
    float fino=ss(.045, .012, PX);
    if(gG<=d+.0006)return made(float3(.98, .84, .55), 1.4, ((float3)(.02)), 0.);
    if(gJ<=d+.0006)return made(lerp(float3(.95, .45, .06), float3(1.1, .80, .30), sat(-h.x*2.)), .5, float3(.10, .03,
        0), 0.);
    if(gA*.8<=d+.0006)return made(float3(1.0, .50, .07), .8, float3(.12, .04, 0), 0.);
    float3 ve=float3(.008, .30, .16), ag=float3(.02, .55, .36), or=float3(.95, .66, .22);
    if(gH<gB) {
        float3 o=float3(h.xy, abs(h.z));
        float3 c=lerp(ve, ag, ss(-.05, .1, h.y));
        c=lerp(c, or, ss(-.055, -.085, h.y)*.8);
        float e=length((o-float3(.095, .045, .070))/float3(1.35, 1.-.9*K(5), 1.2))-.030;
        c*=ss(.0, .014, e)*.8+.2;
        float3 em=((float3)(0));
        if(e<0.) {
            float pu=length(float2((o.x-.098)*2.6, o.y-.045))-.014;
            em=float3(2.4, 1.0, .10)*ss(-.002, .005, pu);
        }
        float bo=ss(.02, -.01, abs(h.y+.045)-.012)*ss(-.02, .05, h.x)*K(2);
        c=lerp(c, float3(.25, .01, .01), bo);
        em+=float3(1.6, .5, .06)*bo*K(3);
        return made(c, 1., em, 0.);
    }
    float an=ancho(gq.x);
    float ps=atan2(gq.z, -gq.y);
    float4 e=escama(float2(ps/TAU*14., -gq.x*11.));
    float pz=ss(.95, .75, abs(ps));
    float3 c=lerp(ve, ag, e.z*.55+.35*ss(1.2, 3., abs(ps)));
    c*=lerp(1., lerp(1.25, .30, ss(.5, 1., e.w)), fino*(1.-pz));
    float la=frac(gq.x*13.);
    c=lerp(c, or*lerp(1., .45+.65*la, ss(.06, .02, PX)), pz);
    n=normalize(n+float3(e.x, e.y, 0)*.35*fino*(1.-pz));
    return made(c, 1.1, ((float3)(0)), 0.);
}

float4 luces(float2 p, float z) {
    float3 c=((float3)(0));
    float a=0.;
    if(K(3)>.01) {
        float2 o=p-HC.xy;
        float cy=cos(K(4));
        float2 q=float2(dot(o, F.xy), dot(o, U.xy));
        q=mul(q, rot(.20))-float2(.34*cy+.02, -.02);
        q.y+=q.x*q.x*.42;
        float L=1.05*K(3);
        float x=q.x/L;
        if(x>-.05&&x<1.05) {
            float n=n3(float3(q.x*6.-T*9., q.y*7., T*2.))*.6+n3(float3(q.x*13.-T*15., q.y*15., T*3.+5.))*.4;
            float w=.030+.20*pow(sat(x), .8);
            float v=abs(q.y+(n-.5)*.16*x)/w;
            float k=ss(1.05, .15, v+x*.55*(.5+n))*ss(-.05, .03, x)*ss(1., .55, x*(.65+.7*n));
            c=lerp(float3(1.3, .10, .0), float3(2.6, 1.25, .20), k)*k*1.15+float3(1.6, 1.3, .8)*pow(k, 4.)*ss(.6, .0, x);
            a=k*.75;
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
