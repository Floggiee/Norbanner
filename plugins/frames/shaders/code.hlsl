void frame(float2 p) {
    float R=1.108,w=.080;
    over(float3(.002,.010,.005),ed(R,w)*.96);
    const float N=88.;
    float gx=a/TAU*N,gy=(r-R)/(w*2.)*2.+1.;
    float i=mod(floor(gx),N),j=floor(gy);
    if(j>=0.&&j<2.) {
        float t=T*(j<1.?.16:-.12);
        float s=frac(i/N*(j<1.?4.:3.)+t+j*.37);
        s=j<1.?s:1.-s;
        float b=pow(s,3.5);
        float2 f=float2(frac(gx),frac(gy));
        float2 q=floor((f-.12)/.76*float2(4.,5.));
        float in_=step(.12,min(f.x,f.y))*step(max(f.x,f.y),.88);
        float on=step(.46,h2(q+float2(i*7.3+j*31.,floor(T*2.5+h1(i+j*50.)*9.)*3.1)))*in_;
        on=lerp(on,.62,ss(.010,.022,PX));
        float3 c=lerp(float3(.006,.30,.07),float3(.55,1.5,.70),pow(s,14.));
        over(c*(b*1.25+.05),on*ed(R,w)*(.2+.8*sat(b*3.)));
        glow(float3(.02,.6,.16)*b*.10*ed(R,w));
    }
    filo(1.192,.007,float3(.10,.42,.20));
    filo(1.024,.007,float3(.10,.42,.20));
}
