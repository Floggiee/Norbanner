void frame(float2 p) {
    float3 c=float3(.30,.07,1.6);
    float pl=.8+.2*sin(T*1.6);
    float o=step(1.,r);
    float w1=max(.0055,PX*.8);
    glow(c*.055*ed(1.11,.085));
    for(int k=0;k<3;k++) {
        float R=k==0?1.022:k==1?1.150:1.205;
        float d=abs(r-R);
        over(c*.8+float3(.10,.12,.10),sat((w1-d)/PX+.5)*pl*(PX>.02&&k==1?0.:1.));
        glow(c*.0013/(d+.010)*ss(.09,.0,d)*o);
    }
    float N=PX>.02?18.:30.;
    float g=(a+T*.22)/TAU*N,i=mod(floor(g),N);
    float2 q=float2((frac(g)-.5)*TAU/N*1.086,r-1.086)/.050;
    q.x*=PX>.02?.62:1.;
    float h=h1(i),z=h1(i+50.);
    float d;
    if(h<.33) {
        d=abs(length(q)-.55);
        d=min(d,z>.5?length(q)-.12:seg(q,float2(0,-.55),float2(0,.55)));
    }
    else if(h<.66) {
        d=min(seg(q,float2(-.55,-.5),float2(0,.62)),seg(q,float2(.55,-.5),float2(0,.62)));
        d=min(d,seg(q,float2(-.55,-.5),float2(.55,-.5)));
    }
    else {
        d=min(seg(q,float2(0,-.65),float2(0,.65)),seg(q,float2(-.5,z>.5?.25:-.25),float2(.5,z>.5?.25:-.25)));
        d=min(d,seg(q,float2(-.4,.65),float2(.4,.65)));
    }
    float s=mod(a-T*.9,TAU)/TAU;
    float b=.45+.9*pow(1.-s,3.);
    float lw=max(.11,PX/.050*.55);
    over(lerp(c,float3(1.1,1.1,1.6),.22+.5*pow(1.-s,6.))*b*1.2,sat((lw-d)*.050/PX+.5));
    glow(c*b*.16*exp(-max(d,0.)*3.5)*ed(1.086,.06));
    float M=PX>.02?36.:90.;
    float g2=(a-T*.16)/TAU*M;
    float t=abs(frac(g2)-.5)*TAU/M*r;
    over(c*.7+.12,sat((w1*.8-t)/PX+.5)*ed(1.178,.016)*(mod(floor(g2),5.)<1.?1.:.45));
}
