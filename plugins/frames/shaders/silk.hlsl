void frame(float2 p) {
    float R=1.098,w=.058,x=(r-R)/w;
    float k=a+T*.55+.35*sin(a*2.-T*.4);
    float3 c=lerp(float3(1.30,.13,.20),float3(1.45,.48,.06),.5+.5*sin(k));
    c=lerp(c,float3(.52,.07,.95),ss(-.1,1.,sin(k+2.3)));
    c*=.92+.16*(1.-x*x);
    over(c*.95,ed(R,w));
    glow(c*.10*exp(-abs(r-R)*14.)*step(R+w,r));
}
