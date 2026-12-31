void frame(float2 p) {
    float g=T*.30;
    float k=dan(a,g);
    float s=ss(-.10,.10,sin(k));
    float gap=ss(.05,.16,abs(sin(k)));
    float3 c=lerp(float3(1.5,.13,.002),float3(.004,.14,1.5),s);
    float o=ss(1.-PX,1.+PX,r),d=max(r-1.02,0.);
    float dir=s>.5?1.:-1.;
    float2 v=rt(T*1.1*dir,u);
    float n=fbm(float3(v*3.,r*7.-T*.9)),m=fb3(float3(v*7.,r*12.-T*1.4));
    float B=ed(1.105,.085);
    over(c*.035+.004,B*gap*.96);
    float fl=ss(.19,.0,d)*(.10+1.35*ss(.34,.70,n)+.5*m*ss(.3,.6,n));
    glow(c*fl*.95*gap*B);
    float qq=abs(r-1.186);
    over(c*.55,sat((fi(.006)-qq)/PX+.5)*gap*(1.-.5*chico()));
    float q=abs(r-1.030);
    over(c*.8+((float3)(.75))*(1.-.8*chico()),sat((max(.013,PX)-q)/PX+.5)*gap);
    glow(c*.0030/(q+.014)*ss(.13,.0,q)*gap*o);
}
