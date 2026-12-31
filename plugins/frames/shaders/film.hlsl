void frame(float2 p) {
    float R=1.115,w=.098,y=r-R;
    float mv=T*.09;
    float3 c=float3(.020,.015,.012)+float3(.10,.085,.07)*abanico(T*.15)*.6;
    over(c,ed(R,w));
    float N=PX>.02?14.:20.;
    float g=(a+mv)/TAU*N,i=mod(floor(g),N);
    float q=(frac(g)-.5)*TAU/N*R;
    float hh=lerp(.045,.078,chico());
    float hw=TAU/N*R*.5-max(.016,PX*.7);
    float m=sat((hw-abs(q))/PX+.5)*sat((hh-abs(y))/PX+.5);
    float h=h1(i),k=q/hw,v=y/hh;
    float3 sky=lerp(float3(.75,.24,.07),float3(.05,.16,.38),h1(i+20.));
    float3 im=lerp(sky,sky.bgr*.35,ss(-.6,1.,v));
    im+=float3(1.1,.75,.40)*ss(.42,.0,length(float2((k-(h-.5)*.9)*hw,y+.004)/.045))*.8;
    im*=ss(-.62,-.42,v-.22*sin(k*3.+h*9.))*.92+.08;
    float L=exp(-pow(dan(a,-T*.7)*1.3,2.));
    over(im*(.40+1.25*L)*(1.+.8*chico()),m);
    float M=N*4.;
    float g2=(a+mv)/TAU*M;
    float q2=(frac(g2)-.5)*TAU/M*R;
    float s=max(.012,PX*.6);
    float ho=sat((s-abs(q2))/PX+.5)*sat((.010-abs(abs(y)-.073))/PX+.5);
    over(float3(.62,.55,.45)*(.35+.9*L),ho*.9*(1.-chico()));
}
