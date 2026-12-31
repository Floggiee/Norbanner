float lv(float i,float s) {
    return (floor(h1(mod(i,24.)+s)*3.)-1.)*.040;
}
void frame(float2 p) {
    float R=1.11,w=.084,y=r-R,e=ed(R,w);
    over(float3(.003,.008,.014),e*.96);
    float g=a/TAU*24.,i=floor(g),q=(frac(g))*TAU/24.*R,L=TAU/24.*R;
    float gr=min(min(q,L-q),abs(abs(y)-.028));
    glow(float3(.02,.13,.20)*sat((.0025-gr)/PX+.5)*e*ss(.022,.010,PX));
    for(int k=0;k<2;k++) {
        float f=float(k),s=f*50.+3.;
        float A0=lv(i-1.,s),A1=lv(i,s),A2=lv(i+1.,s);
        float d=abs(y-A1);
        d=min(d,length(float2(q,max(max(min(A0,A1)-y,y-max(A0,A1)),0.))));
        d=min(d,length(float2(L-q,max(max(min(A2,A1)-y,y-max(A2,A1)),0.))));
        float t=f<.5?mod(a+T*1.0,TAU)/TAU:mod(-a+T*.8,TAU)/TAU;
        float b=pow(t,2.2);
        float3 c=f<.5?float3(.02,.85,1.4):float3(1.6,.42,.03);
        float ww=max(.0065,PX*.9);
        over(c*.8+((float3)(.9))*pow(t,9.),sat((ww-d)/PX+.5)*b*e);
        glow(c*b*.0022/(d+.012)*ss(.07,.0,d)*e);
    }
    filo(1.196,.007,float3(.18,.48,.60));
    filo(1.024,.007,float3(.18,.48,.60));
}
