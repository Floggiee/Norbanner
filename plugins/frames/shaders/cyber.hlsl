void frame(float2 p) {
    float tq=floor(T*10.);
    float bur=step(.62,h1(floor(T*1.3)));
    float sc=floor(a/TAU*20.);
    float gl=step(.80,h2(float2(mod(sc,20.)+2.,mod(tq,97.))))*bur;
    float of=gl*(h2(float2(mod(sc,20.),mod(tq,89.)+5.))-.5)*.045;
    float R=1.108+of,w=.070;
    float3 Y=float3(1.05,.76,.015);
    if(gl>.5) {
        over(float3(.0,.85,1.),ed(R-.022,w*.55)*.85);
        over(float3(1.1,.02,.42),ed(R+.022,w*.55)*.85);
    }
    over(float3(.018,.018,.022)+((float3)(.07))*abanico(T*.2),ed(R,w));
    float g=(a+T*.05)/TAU*8.,i=mod(floor(g),8.),q=frac(g);
    float L=TAU/8.*R;
    float s=q*L;
    float bev=(r-R)*.9;
    float pl=sat((min(s-.02-bev-.05,L-.02-s+bev-.05))/PX+.5);
    float hz=mod(i,4.)==1.?1.:0.;
    float st=sat((abs(frac((s+(r-R))/.075)-.5)-.25)*.075/PX+.5);
    float sh=.55+.55*abanico(T*.35)*.6+.08*n3(float3(p*40.,1.));
    float m=pl*ed(R,w-.016);
    if(mod(i,2.)<1.)over(Y*sh,m);
    else if(hz>.5)over(Y*sh,m*st);
    else  {
        float b=(frac((s)/.028)<.55?1.:0.)*step(abs(r-R),.022);
        b=lerp(b,.5*step(abs(r-R),.03),ss(.012,.022,PX));
        over(float3(.02,.85,1.1)*(.35+.9*step(frac(s/L-T*.6),.35)),m*b);
    }
    if(gl>.5)glow(float3(.5,.45,.1)*step(.5,frac(r*60.))*ed(R,w)*.35);
}
