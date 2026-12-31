void frame(float2 p) {
    float R=1.11,w=.084,x=(r-R)/w;
    over(float3(.012,.016,.022)+float3(.05,.055,.06)*abanico(T*.2),ed(R,w));
    const float N=10.;
    float q=(frac(a/TAU*N)-.5),i=floor(a/TAU*N);
    float b=.75+.25*sin(T*2.2)+.35*pow(.5+.5*cos(dan(i/N*TAU,-T*1.4)),6.);
    float px=PX/(TAU*R/N);
    float co=ss(.30+px,.30-px,abs(q));
    float al=frac(q*18.);
    float cu=lerp(sin(al*PI),.7,ss(.010,.02,PX));
    float3 c=float3(.42,.17,.065)*(.20+1.0*cu*sat(1.-x*x*.8))*(.35+.6*abanico(T*.25+1.));
    float lz=ss(.5,.34,abs(q)-.0)*(1.-co);
    glow(float3(.10,.75,1.4)*b*(1.-co)*(.12+.88*pow(sat(1.-x*x),1.5))*.8*ed(R,w));
    over(c,co*sat((.70-abs(x))*w/PX+.5));
    filo(1.188,.012,float3(.62,.66,.70));
    float d=abs(r-1.024);
    over(float3(.65,1.35,1.6)*b,sat((fi(.010)-d)/PX+.5));
    glow(float3(.06,.55,1.3)*b*.0028/(d+.014)*ss(.16,.0,d)*step(1.,r+.02));
}
