void frame(float2 p) {
    float o=ss(1.-PX,1.+PX,r),d=max(r-1.02,0.);
    float n=fbm(float3(u*3.4,r*4.5-T*1.5)),m=fb3(float3(u*8.,r*9.-T*2.6));
    float pw=.85+.15*sin(T*3.)+.12*sin(T*13.);
    float B=ed(1.105,.085);
    over(float3(.045,.012,.001),B*.96);
    float k=ss(.20,.0,d)*(.12+1.35*ss(.34,.70,n)+.5*m*ss(.3,.6,n))*pw;
    float3 c=lerp(float3(.95,.13,.0),float3(1.7,.80,.07),sat(k*.95));
    glow(c*k*.95*B);
    filo(1.186,.008,float3(1.1,.72,.20));
    float q=abs(r-1.026);
    over(lerp(float3(1.7,1.4,.75),float3(1.6,.85,.12),chico()),sat((max(.011,PX)-q)/PX+.5));
    float g=a/TAU*18.,tq=floor(T*7.);
    float i=mod(floor(g),18.);
    float on=step(.84,h2(float2(i+1.,mod(tq,91.))));
    float yy=1.11+.04*(n3(float3(a*14.,tq,1.))-.5)*2.;
    glow(float3(.35,.8,1.6)*on*.0035/(abs(r-yy)+.006)*ss(.05,.0,abs(r-yy))*sin(frac(g)*PI)*1.2*B);
}
