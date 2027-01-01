// The Reaper holds the picture from behind.
// K: 0 breath, 1-2 where it looks, 3 angle of the scythe, 4 slash, 5 fingers, 6 eyes, 7 blink.
// Made by `source/vivos/hlsl.py` from `source/vivos/parca.glsl`.

#define ZMAX .60
#define PASOS 52
#define FRENO .78
static float3 F0[4], F1[4], F2[4];
static float2 GU;

void prepara() {
    for(int i=0;i<4;i++) {
        float f=float(i), t=1.46+f*.155;
        float g=.05*sin(K(5)*3.-f*.9)*ss(.3, 1., sin(K(5)*.7));
        float2 u=float2(sin(t), cos(t));
        F0[i]=float3(u*1.20, .02);
        F1[i]=float3(u*1.075, .185+g);
        F2[i]=float3(u*(.80-.045*abs(f-1.3))+float2(0, -.02*f), .055+g*1.6);
    }
    GU=float2(cos(K(3)), sin(K(3)));
}
static float gC, gB, gS, gR, gV, gM;

float map(float3 p) {
    float3 o=float3(abs(p.x), p.yz);
    float re=.012*K(0);
    gR=length(float2(length(p.xy)-1.04, p.z))-.030;
    float3 h=p-float3(K(1)*.03, 0, 0);
    float d=elip(h-float3(0, 1.36+re, -.06), float3(.34, .37, .31));
    d=smin(d, cono(h, float3(0, 1.52, -.08), float3(.05, 1.74+re, -.20), .20, .05), .10);
    d=smin(d, cono(o, float3(.20, 1.14, -.14), float3(.86, .86, -.16), .20, .15), .14);
    d=smin(d, cono(o, float3(.86, .86, -.16), float3(1.16, .20, -.10), .15, .10), .10);
     {
        float pl=length(p.xy);
        d+=.016*sin((pl-1.0)*46.+1.6*sin(atan2(o.x, p.y)*3.)+n3(p*3.)*3.)*ss(.05, .5, o.x)*ss(1.42, 1.15, p.y)
            +.008*(n3(p*6.)-.5);
    }
    gV=elip(h-float3(0, 1.315+re, .17), float3(.205, .270, .27));
    d=smax(d, -gV, .03);
    gC=d;
    float3 s=float3(abs(h.x-K(1)*.02), h.y-1.33-re-K(2)*.01, h.z);
    float k=elip(s-float3(0, .03, -.02), float3(.150, .165, .150));
    k=smin(k, elip(s-float3(0, -.12, .03), float3(.088, .085, .09)), .05);
    k=smin(k, elip(s-float3(.085, -.045, .085), float3(.055, .030, .045)), .03);
    k=smax(k, -elip(s-float3(.066, .018, .140), float3(.046, .042, .075)), .02);
    k=smax(k, -elip(s-float3(.0, -.052, .150), float3(.020, .034, .05)), .012);
    gB=k;
    if(length(o.xy-float2(1.02, -.12))<.62)[loop] for(int i=ZERO;i<4;i++) {
        gB=min(gB, min(cono(o, F0[i], F1[i], .026, .020), cono(o, F1[i], F2[i], .021, .009)));
        gB=smin(gB, length(o-F1[i])-.032, .015);
        gB=smin(gB, length(o-F0[i])-.036, .02);
        gB=smin(gB, length(o-lerp(F1[i], F2[i], .52))-.021, .01);
    }
    float2 g=float2(dot(p.xy, GU), dot(p.xy, float2(-GU.y, GU.x)));
    gM=max(length(float2(g.x-.10*sin(g.y*1.4), p.z+.24))-.026, abs(g.y+.04)-1.56);
    float r=length(g), t=atan2(g.x-.02, g.y);
    float x=t/1.25;
    float w=.115*pow(sat(1.-x), .65);
    float c=1.44-.16*x*x;
    float b=max(max(abs(r-c)-w, -t-.06), t-1.25);
    b=max(b, abs(p.z+.06-.16*sat(x))-.006-.020*sat((r-c+w)/(.1+w)));
    gS=b*.8;
    return min(min(min(gC, gB), min(gS, gM)), gR);
}

Mat mat(float3 p, inout float3 n) {
    float d=map(p);
    float u=n3(p*8.)*.6+n3(p*22.)*.4;
    if(gR<=d+.0005)return made(float3(.26, .27, .30)*(.7+.5*u), 1., float3(.0, .05, .035), .9);
    if(gS<=d+.0005) {
        return made(lerp(float3(.80, .85, .90), float3(.30, .26, .25), ss(.5, .72, u)*.7), 1., float3(.02, .05, .045)
            +float3(.1, .5, .4)*sat(K(4))*.4, .95);
    }
    if(gM<=d+.0005)return made(float3(.16, .095, .055)*(.5+u), .5, ((float3)(0)), 0.);
    if(gB<=d+.0005) {
        float de=p.y>.9?1.:0.;
        float3 c=lerp(float3(.80, .74, .60), float3(.34, .25, .15), ss(.42, .66, u));
        float3 em=((float3)(0));
        if(de>.5) {
            c*=.50;
            float3 s=float3(abs(p.x-K(1)*.05), p.y-1.33-.012*K(0)-K(2)*.01, p.z);
            float e=length((s.xy-float2(.066, .018))/float2(1., 1.-.9*K(7)));
            em=float3(.15, 2.1, 1.35)*(halo(e, .012, .07)*1.4+ss(.016, .008, e)*1.5)*K(6);
            c=lerp(c, ((float3)(.01)), ss(.055, .040, e));
            float di=abs(frac(s.x*34.)-.5);
            c*=lerp(1., .25, ss(.12, .0, di)*ss(.03, .018, abs(s.y+.135)));
        }
        return made(c, .5, em, 0.);
    }
    float in_=ss(.03, -.02, gV);
    float3 c=lerp(float3(.040, .042, .055), float3(.075, .080, .10), u);
    c*=lerp(1., .15, in_);
    return made(c, .25, float3(.0, .10, .07)*in_*K(6)*.4, 0.);
}

float4 luces(float2 p, float z) {
    float3 c=((float3)(0));
    float a=0., r=length(p);
    [loop] for(int i=ZERO;i<7;i++) {
        float f=float(i), v=.10+.07*h1(f), u=frac(T*v+h1(f+4.)), s=i%2==0?1.:-1.;
        if(z<.0) {
            float b=s*(1.06+.30*h1(f+8.)), y0=-1.5+u*2.7, v=(y0-p.y)/.62;
            float x=p.x-b-.09*sin((y0-v*.62)*5.+f*3.)-.03*v*sin(v*13.-T*4.+f);
            float an=.030*(1.-.6*sat(v));
            float k=v<1.?exp(-x*x/(an*an))*exp(-pow(max(-v, 0.)*.62/.028, 2.))*pow(1.-sat(v), 1.6):0.;
            c+=float3(.12, .95, .66)*k*ss(0., .15, u)*ss(1., .7, u)*.8;
        }
    }
    if(z<-5.&&r<1.)c+=float3(.03, .45, .30)*pow(ss(.68, 1., r), 2.)*.30;
    if(K(4)>.03) {
        float2 g=float2(dot(p, GU), dot(p, float2(-GU.y, GU.x)));
        float t=mod(-atan2(g.x, g.y)+.3, TAU)/2.6;
        float k=ss(1.62, 1.45, r)*ss(1.02, 1.3, r)*pow(1.-sat(t), 1.5)*ss(0., .10, t)*sat(K(4));
        c+=float3(.25, 1.3, .92)*k*k*.8;
        a=max(a, k*.15);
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
