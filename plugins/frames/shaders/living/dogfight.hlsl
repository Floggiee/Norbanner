// The picture is a moon with four ships around it.
// K: 0-3 angle of each, 4 shot, 5 age of the blast, 6-8 where, 9 haste, 10 who shoots.
// Made by `source/vivos/hlsl.py` from `source/vivos/naves.glsl`.

#define ZMAX 1.5
#define PASOS 54
#define FRENO .9
#define RO 1.36
static float3 NP[4], NF[4], NU[4], NS[4];

float3 orb(int i, float a) {
    float3 u, v;
    if(i<2) {
        u=normalize(float3(.94, .34, .0));
        v=normalize(float3(.10, -.28, .95));
    }
    else if(i==2) {
        u=normalize(float3(.50, -.86, .0));
        v=normalize(float3(.30, .17, -.94));
    }
    else {
        u=normalize(float3(.98, -.18, .0));
        v=normalize(float3(-.06, -.34, -.94));
    }
    float R=i==3?1.24:i==1?RO-.03:RO;
    return (u*cos(a)+v*sin(a))*R;
}

void prepara() {
    for(int i=0;i<4;i++) {
        float a=K(i);
        float3 p=orb(i, a), q=orb(i, a+.02);
        NP[i]=p;
        NF[i]=normalize(q-p);
        float3 u=normalize(p);
        float b=(i==2?.5:.25)*sin(T*1.3+float(i)*2.);
        float3 s=cross(NF[i], u);
        NU[i]=u*cos(b)+s*sin(b);
        NS[i]=cross(NF[i], NU[i]);
    }
}
static float gC, gE;
static int gN;
static float3 gq;

float nave(float3 q, int k) {
    float d;
    float3 o=float3(q.xy, abs(q.z));
    if(k==2||k==1) {
        d=cono(o, float3(.17, -.005, .018), float3(-.09, .0, .02), .010, .034);
        d=min(d, elip(q-float3(-.01, .030, 0), float3(.065, .026, .026)));
        float w=max(max(abs(o.y+.02+o.z*.35)-.007, -(o.x+.13-o.z*.18)), max(o.x-.05+o.z*.62, o.z-.20));
        d=min(d, w);
        d=min(d, cono(o, float3(.10, -.09, .195), float3(-.13, -.09, .195), .007, .013));
        d=min(d, cono(o, float3(-.05, .01, .055), float3(-.14, .01, .055), .026, .022));
    }
    else {
        d=cono(o, float3(.20, .0, 0), float3(-.10, .008, 0), .008, .040);
        d=min(d, elip(q-float3(.03, .032, 0), float3(.060, .022, .020)));
        float w=max(max(abs(o.y)-.007, -(o.x+.10-o.z*.50)), max(o.x-.01-o.z*.28, o.z-.21));
        d=min(d, w);
        d=min(d, cono(o, float3(.15, .0, .205), float3(-.05, .0, .205), .006, .012));
        d=min(d, cono(o, float3(-.04, .016, .06), float3(-.14, .016, .06), .028, .022));
        d=min(d, max(max(abs(o.z-.03-.25*(q.y-.02))-.006, abs(q.y-.065)-.045), abs(q.x+.10+.5*(q.y-.02))-.035));
    }
    return d;
}

float map(float3 p) {
    gC=9.;
    gN=0;
    [loop] for(int i=ZERO;i<4;i++) {
        float3 q=p-NP[i];
        float l=length(q);
        float d=l-.40;
        if(d<.06) {
            q=float3(dot(q, NF[i]), dot(q, NU[i]), dot(q, NS[i]))/1.35;
            d=nave(q, i)*1.35;
            if(d<gC)gq=q;
        }
        if(d<gC) {
            gC=d;
            gN=i;
        }
    }
    return gC;
}

Mat mat(float3 p, inout float3 n) {
    map(p);
    float3 q=gq;
    bool m=gN==2||gN==1;
    float3 b=m?float3(.20, .21, .25):float3(.72, .74, .78), a=gN==0?float3(.05, .28, .75):gN==3?float3(.95, .45,
        .05):float3(.75, .03, .03);
    float3 c=b*(.85+.3*h2(floor(q.xz*60.)));
    float z=abs(q.z);
    c=lerp(c, a, ss(.012, .004, abs(z-.13))+step(.19, z)*.8+ss(.02, .01, abs(q.x-.10))*.9);
    if(length((q-float3(m?-.01:.03, .045, 0))/float3(1.2, .5, .45))<.050)c=float3(.02, .05, .09);
    float3 e=((float3)(0));
    float mo=step(q.x, -.125);
    e=(m?float3(2.6, .35, .10):float3(.35, 1.3, 2.8))*mo;
    e+=float3(2.2, 1.2, .5)*max(0., .05/(K(5)*K(5)*4.+.02)-.1)*exp(-4.*length(p-float3(K(6), K(7), K(8))));
    return made(c, 1.2, e, .35);
}

float4 luces(float2 p, float z) {
    float3 c=((float3)(0));
    float r=length(p), a=0.;
    bool tapa=z>-5.;
    if(r<1.) {
        if(!tapa) {
            float li=dot(normalize(float3(p, sqrt(max(0., 1.-r*r)))), normalize(float3(-.55, .55, .62)));
            a=.62*ss(.35, -.35, li)*ss(.35, 1., r);
            c+=float3(.12, .35, .9)*pow(ss(.72, 1., r), 3.)*.55*sat(li+.45);
        }
    }
    else {
        float d=r-1.;
        float li=.55+.45*dot(p/r, normalize(float2(-.7, .7)));
        c+=float3(.14, .42, 1.1)*(exp(-d*13.)*.95+exp(-d*60.)*1.1)*li*(tapa?.0:1.);
        if(!tapa) {
            float2 g=p*5., i=floor(g);
            float2 o=(float2(h2(i), h2(i+7.))-.5)*.7;
            float s=step(.62, h2(i+3.))*ss(1.75, 1.55, r);
            c+=float3(.9, .95, 1.2)*s*max(0., .0022/(dot(g-i-.5-o, g-i-.5-o)+.0016)-.06)*(.55+.45*sin(T*2.+h2(i)
                *40.))*.6;
        }
    }
    [loop] for(int i=ZERO;i<4;i++) {
        bool m=i==2||i==1;
        float3 col=m?float3(1.9, .30, .07):float3(.12, .75, 2.1);
        [loop] for(int j=ZERO;j<16;j++) {
            float k=float(j)/16.;
            float3 q=orb(i, K(i)-.13-k*(.42+.35*K(9)));
            if((q.z<0.&&r<1.)||q.z<z-.05)continue;
            float l=dot(p-q.xy, p-q.xy);
            float w=.0009*(1.-k);
            c+=col*(1.-k)*(1.-k)*max(0., w/(l+.0006)-.03)*.42;
        }
    }
    if(K(4)>=0.) {
        int de=K(10)<.5?1:3;
        [loop] for(int j=ZERO;j<4;j++) {
            float u=K(4)*1.9-float(j)*.20;
            if(u<0.||u>1.)continue;
            [loop] for(int s=ZERO;s<2;s++) {
                float3 x=orb(de, K(de)+.10+u*.85)+NS[de]*(s==0?.22:-.22)*(de==3?1.:.9);
                float3 y=orb(de, K(de)+.10+u*.85+.11)+NS[de]*(s==0?.22:-.22)*(de==3?1.:.9);
                if((x.z<0.&&r<1.)||x.z<z-.05)continue;
                float2 e=y.xy-x.xy, w=p-x.xy;
                float h=sat(dot(w, e)/(dot(e, e)+1e-5));
                float l=length(w-e*h);
                c+=(de==1?float3(2.4, .20, .10):float3(.25, 2.3, .55))*halo(l, .012, .10)*1.3+((float3)(1.5))
                    *ss(.012, .004, l);
            }
        }
    }
    if(K(5)<1.2) {
        float u=K(5);
        float2 q=p-float2(K(6), K(7));
        if(!(K(8)<0.&&r<1.)) {
            float l=length(q);
            float R=.34*(1.-exp(-u*6.));
            float n=n3(float3(q*9., u*4.))*.6+n3(float3(q*21., u*7.))*.4;
            float k=ss(R, R*.25, l+(n-.5)*.30*R/.34)*exp(-u*3.2);
            c+=lerp(float3(1.5, .18, .02), float3(3.2, 2., .8), k)*k*2.;
            a=max(a, k*.8);
            c+=float3(.6, .8, 1.4)*ss(.030, .0, abs(l-u*.75))*exp(-u*4.)*1.2;
            [loop] for(int i=ZERO;i<12;i++) {
                float f=float(i), t=h1(f+2.)*TAU;
                float2 o=float2(cos(t), sin(t))*(.25+.75*h1(f+9.))*(1.-exp(-u*3.))*.9;
                float d=dot(q-o, q-o);
                c+=float3(2.6, 1.2, .35)*halo(sqrt(d), .012, .07)*1.1*ss(1.1, .1, u);
            }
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
