// A mechanical dragon: toothed gates close over the picture.
// K: 0 how open, 1-2 where it looks, 3 anger, 4 blink, 5 steam.
// Made by `source/vivos/hlsl.py` from `source/vivos/dragon.glsl`.

#define NPL 11
static const float2 V[66]={ float2(0, 1.66), float2(.07, 1.46), float2(.130, 1.20), float2(.10, 1.02), float2(.045,
    .88), float2(0, .84), float2(.11, 1.25), float2(.17, 1.40), float2(.42, 1.38), float2(.76, 1.13), float2(.46, 1.18),
    float2(.17, 1.10), float2(.13, .97), float2(.22, 1.01), float2(.46, 1.07), float2(.80, .93), float2(.84, .74),
    float2(.46, .95), float2(.22, 1.41), float2(.38, 1.50), float2(.62, 1.60), float2(.90, 1.79), float2(.80, 1.50),
    float2(.50, 1.32), float2(1.09, .42), float2(1.14, .64), float2(1.23, 1.02), float2(1.29, .68), float2(1.25, .40),
    float2(1.15, .24), float2(1.145, .16), float2(1.22, .36), float2(1.38, .66), float2(1.39, .30), float2(1.29, .04),
    float2(1.15, -.10), float2(0, -.90), float2(.065, -.95), float2(.14, -1.06), float2(.155, -1.20), float2(.07,
    -1.36), float2(0, -1.54), float2(.16, -1.01), float2(.60, -.85), float2(.97, -.46), float2(1.07, -.49), float2(.74,
    -.96), float2(.20, -1.19), float2(1.14, -.20), float2(1.24, -.02), float2(1.42, .20), float2(1.38, -.14),
    float2(1.24, -.42), float2(1.10, -.48), float2(.78, -.97), float2(.96, -.78), float2(1.10, -.58), float2(1.34,
    -.32), float2(1.22, -.72), float2(.96, -1.02), float2(.026, 1.34), float2(.050, 1.24), float2(.056, 1.08),
    float2(.034, 1.00), float2(.016, 1.02), float2(.016, 1.30)};
static const float PH[11]={.38, .32, .25, .26, .16, .17, .33, .26, .16, .15, .41};
static const float PB[11]={.09, .07, .05, .07, .07, .07, .09, .05, .07, .07, .015};
static const int PG[11]={1, 1, 1, 1, 0, 0, 2, 2, 0, 2, 1};
static const float3 PV[11]={((float3)(0)), ((float3)(0)), ((float3)(0)), float3(.3, 1.4, -.5), float3(1.12, .3, -1),
    float3(1.15, 0, -1.2), ((float3)(0)), ((float3)(0)), float3(1.12, -.35, -1.2), float3(.85, -.95, -1), ((float3)(0))};
static float AB, TY, BY, VA;
static float2 OJ;
static float gD, gS, gZ;
static int gM;
static float3 gq;
static float2 gG;

void pon(float d, float h, float b, int m, float2 g, float2 q) {
    gS=min(gS, d);
    if(d<0.) {
        float z=h+min(-d, b);
        if(z>gZ) {
            gZ=z;
            gM=m;
            gD=d;
            gG=-d<b?g:((float2)(0));
            gq=float3(q, z);
        }
    }
}

void placas(float2 p) {
    float2 a=float2(abs(p.x), p.y);
    float sx=p.x<0.?-1.:1.;
    gZ=-9.;
    gS=9.;
    gM=0;
    [loop] for(int k=ZERO;k<NPL;k++) {
        float2 q=a-float2(0, PG[k]==1?TY:PG[k]==2?BY:0.);
        float gi=PV[k].z*VA;
        if(PV[k].z!=0.)q=mul((q-PV[k].xy), rot(gi))+PV[k].xy;
        int o=k*6;
        float d=99., s=1.;
        float2 vj=V[o+5], ce=((float2)(0));
        [loop] for(int i=ZERO;i<6;i++) {
            float2 vi=V[o+i], e=vj-vi, w=q-vi, c=w-e*sat(dot(w, e)/dot(e, e));
            float l=dot(c, c);
            if(abs(vi.x)+abs(vj.x)>.001&&l<d) {
                d=l;
                ce=c;
            }
            bool3 t=bool3(q.y>=vi.y, q.y<vj.y, e.x*w.y>e.y*w.x);
            if(all(t)||all(!(t)))s=-s;
            vj=vi;
        }
        d=s*sqrt(d);
        float2 g=mul((ce/max(length(ce), 1e-5)*s), rot(-gi));
        g.x*=sx;
        pon(d+.006, PH[k], PB[k], k+1, g, q);
    }
}

void aroSeg(float2 p, float R, float w, float N, float h) {
    float r=length(p), an=atan2(p.x, p.y)/TAU*N, fa=frac(an)-.5;
    float se=abs(fa)*TAU/N*r-.5*TAU/N*R+.012, ra=abs(r-R)-w;
    float2 u=p/max(r, 1e-4);
    pon(max(ra, se), h, .022, 20, ra>se?u*sign(r-R):float2(u.y, -u.x)*sign(fa), p);
}

void carril(float2 p) {
    float y=(length(p)-1.012)/.016;
    if(abs(y)<1.)pon(-.001, .06+.016*sqrt(1.-y*y), 0., 21, ((float2)(0)), p);
}

void piston(float2 p, float X, float y1, float y0) {
    float x=abs(p.x)-X, md=lerp(y1, y0, .52);
    if(p.y<y1&&p.y>y0) {
        bool ca=p.y<md;
        float R=ca?.040:.022;
        gS=min(gS, abs(x)-R);
        if(abs(x)<R) {
            float z=.13+sqrt(R*R-x*x);
            if(z>gZ) {
                gZ=z;
                gM=ca?23:22;
                gD=p.y-md;
                gG=float2(x/max(z-.13, .004)*sign(p.x), 0);
            }
        }
    }
}

void compuertas(float2 p, float n, float k, float H) {
    float r=length(p), h=H*AB+.004, f=frac(p.x*n)-.5, c=(abs(f)*2.-.5)*k, dp=sign(f)*2.*n*k, cu=(1.-p.x*p.x)*.06
        *AB;
    float2 u=p/max(r, 1e-4);
    float no=1./sqrt(1.+dp*dp);
    float d=-(p.y-h-c-cu)*no;
    pon(max(d, r-1.), .155, .040, 24, d>r-1.?float2(dp, -1.)*no:u, p);
    float s=lerp(1., -1., step(.02, AB)*ss(.0, .4, AB));
    d=(p.y+h-c*s+cu)*no;
    pon(max(d, r-1.), .145, .040, 25, d>r-1.?float2(-dp*s, 1.)*no:u, p);
}

float cepillado(float2 p) {
    float c=n3(float3(p*float2(4., 60.), 1.))*.5+n3(float3(p*float2(60., 4.), 3.))*.5;
    return lerp(.5, c, ss(.012, .004, PX));
}

void prepara() {
    AB=K(0);
    TY=lerp(-.46, 0., AB);
    BY=lerp(.36, 0., AB);
    OJ=float2(K(1), K(2));
    VA=.06*sin(T*1.3)+.22*K(3)-.06;
}

float alto(float2 p) {
    placas(p);
    aroSeg(p, 1.078, .050, 32., .10);
    carril(p);
    piston(p, 1.03, .58+TY, -.52+BY);
    compuertas(p, 3.2, .20, .90);
    return gZ;
}

Mat mat(float3 p, inout float3 n) {
    float3 ac=float3(.50, .54, .62), gr=float3(.15, .165, .20), co=float3(1.05, .46, .17);
    float3 lz=float3(2.6, .70, .06);
    float r=length(p.xy);
    float fino=ss(.045, .012, PX);
    float ce=cepillado(p.xy);
    float ra=.5+K(3)*.9;
    if(gM==21)return made(((float3)(.02)), .5, lz*(.55+.45*sin(atan2(p.y, p.x)*2.-T*2.4))*ra*1.1, 0.);
    if(gM==20) {
        float3 c=lerp(gr, ac*.7, .4)*(.8+.4*ce);
        float an=frac(atan2(p.x, p.y)/TAU*32.)-.5;
        float pe=length(float2(an*TAU/32.*1.08, r-1.078))-.014;
        c=lerp(c, gr*.3, ss(.006, .0, abs(pe))*fino);
        return made(c, 1., ((float3)(0)), 1.);
    }
    if(gM==22)return made(float3(.95, .96, 1.), 1., ((float3)(.03)), 1.);
    if(gM==23)return made(co*.8, 1., ((float3)(0)), 1.);
    if(gM>=24) {
        float s=gM==24?1.:-1.;
        float3 c=lerp(gr, ac, .28)*(.75+.5*ce);
        float f=-gD;
        float li=min(abs(f-.13), abs(f-.30));
        c*=lerp(1., .25, ss(.014, .006, li)*fino);
        float3 e=lz*ss(.022, .006, abs(f-.215))*ss(.72, .45, abs(p.x))*(.35+.5*K(3));
        c=lerp(c, float3(1., .97, .92), ss(.045, .02, f)*step(r, .985)*.8);
        return made(c, 1., e, 1.);
    }
    int k=gM-1;
    float2 q=gq.xy;
    float3 c=k==10?co:(k==3||k==4||k==5||k==8||k==9)?lerp(ac, gr, .35):ac;
    if(k==2||k==7)c=lerp(gr, ac, .35);
    c*=.82+.36*ce;
    if(k==3||k==4||k==5||k==8||k==9) {
        float pu=k==3?ss(1.56, 1.74, q.y):0.;
        c=lerp(c, co, max(pu, ss(.035, .02, -gD)*.75));
    }
    c=lerp(c, c*1.9+.08, ss(.016, .006, -gD)*.55);
    if(k<=2||k==6||k==7)c*=lerp(1., .35, ss(.010, .004, abs(-gD-.045))*fino*.7);
    float3 e=((float3)(0));
    if(k==2||k==1||k==0) {
        float2 w=mul((q-float2(.285, 1.060)-float2(OJ.x*sign(p.x)*.012, OJ.y*.006)), rot(.20));
        float oj=max(abs(w.y)-lerp(.028, .038, K(3))*(1.-.95*K(4))*(1.-abs(w.x)/.155), abs(w.x)-.14);
        if(k!=0) {
            c=lerp(c, ((float3)(.01)), ss(.030, .015, oj));
            e=lerp(float3(3.2, .9, .07), float3(3.2, 2.3, 1.1), ss(.0, -.022, oj))*ss(.004, -.004, oj)*lerp(1., 1.6,
                K(3));
        }
    }
    if(k==0) {
        float na=length((q-float2(.052, .925))*float2(1., .6))-.012;
        c=lerp(c, ((float3)(.01)), ss(.006, -.002, na));
        e+=lz*ss(.004, -.006, na)*(.2+K(3)*.8);
    }
    if(k==6) {
        e+=lz*ss(.010, .004, abs(q.x-.048))*ss(-.98, -1.02, q.y)*ss(-1.26, -1.22, q.y)*ra*.7;
    }
    return made(c, 1., e, .92);
}

float4 luces(float2 p, float z) {
    float3 c=((float3)(0));
    float a=0., r=length(p);
    float3 lz=float3(1.6, .42, .04);
    if(z<-5.&&r<1.)c+=lz*pow(ss(.84, 1., r), 2.)*.28*(.6+.9*K(3));
    float2 o=float2(abs(p.x)-.285, p.y-TY-1.06);
    c+=lz*max(0., .0035/(dot(o*float2(.55, 1.), o*float2(.55, 1.))+.006)-.06)*.34*(.5+K(3))*(1.-K(4));
    if(K(3)>.45||K(5)>.01) {
        float f=max(K(5), ss(.45, 1., K(3))*.55)*ss(.05, .5, AB);
        [loop] for(int i=ZERO;i<3;i++) {
            float s=float(i)-1.;
            float k=floor(T*7.+s);
            float2 u=float2(s*.42+.1*(h1(k)-.5), .80*AB+.10+TY*.3), w=float2(s*.36+.2*(h1(k+4.)-.5), -.80*AB-.08
                +BY*.3);
            float g=chispazo(p, u, w, s*7.+20., .30)*step(z, .1);
            c+=(float3(1.9, .62, .10)*g+float3(1.4, 1.1, .7)*g*g*.3)*f*1.2;
        }
    }
    if(K(5)>.01) {
        float u=1.-K(5);
        [loop] for(int i=ZERO;i<8;i++) {
            float f=float(i);
            float s=mod(f, 2.)*2.-1.;
            float2 o=float2(s*(.98+u*(.25+.35*h1(f))), (h1(f+3.)-.5)*.9+u*.35*h1(f+5.));
            float l=length(p-o);
            float R=.06+.16*u;
            float k=ss(R, .0, l)*(1.-u)*.35*ss(0., .08, u);
            c+=float3(.55, .58, .62)*k;
            a+=k;
        }
        [loop] for(int i=ZERO;i<10;i++) {
            float f=float(i);
            float2 v=float2(h1(f+11.)-.5, .2+h1(f+13.)*.8)*2.2;
            float2 o=float2((h1(f+17.)-.5)*1.4, 0.)+v*u-float2(0, 2.2*u*u);
            float l=dot(p-o, p-o);
            c+=float3(2.6, 1.0, .2)*halo(sqrt(l), .012, .07)*1.1*ss(1., .3, u)*ss(.0, .03, u);
        }
    }
    return float4(c, a);
}

float4 rayo(float2 p) {
    float z=alto(p), r=length(p);
    float3 C=((float3)(0));
    float A=0.;
    if(z>-5.) {
        float3 n=normalize(float3(gG*(gM>=24?.9:1.), 1.));
        Mat m=mat(float3(p, z), n);
        float som=1., ao=1.;
        [loop] for(int i=ZERO;i<3;i++) {
            float s=i==0?.05:i==1?.12:.24;
            float h=alto(p+SOL.xy*s)-(z+SOL.z*s*.75);
            som=min(som, 1.-.85*ss(-.03, .05, h));
            if(h>-5.)ao=min(ao, 1.-.45*ss(.0, .20, h+SOL.z*s*.75));
        }
        C=luzDe(m, n, ao, som);
        A=1.;
    }
    else if(r<1.) {
        alto(p+float2(-.05, .08));
        A=.55*ss(.16, -.02, gS);
    }
    float4 g=luces(p, z>-5.?z:-9.);
    return float4(C+g.rgb, max(A, sat(g.a)));
}
