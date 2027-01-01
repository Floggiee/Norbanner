void frame(float2 p) {
    float R=1.11,w=.082,x;
    tor(R,w,x);
    float e=ed(R,w);
    float2 v=rt(-T*.10,u);
    float o=fb3(float3(v*2.4,T*.06)),n=n3(float3(v*4.2+o*1.3,x*.35+T*.08)),n2=n3(float3(v*8.-o*1.6,x*.5-T*.07));
    float k=pow(1.-abs(n*2.-1.),5.)+.45*pow(1.-abs(n2*2.-1.),7.);
    k*=.35+1.1*ss(.35,.65,o);
    float3 c=float3(.016,.007,.006)+float3(.12,.008,.002)*ss(.3,.7,o)+float3(.85,.075,.005)*k+float3(.75,.33,.04)*k*k*k;
    c*=.45+.65*(1.-x*x);
    over(c,e);
    glow(float3(1.1,.12,.01)*.09*exp(-abs(r-R)*12.)*(1.-e));
    vidrio(R,w,.5);
}
