void frame(float2 p) {
    float R=1.10,d=abs(r-R);
    over(float3(.16,.19,.23)*.5,sat((fi(.006)-d)/PX+.5)*.75);
    float s=mod(a+T*1.25,TAU)/TAU;
    float k=1.-s;
    float tl=exp(-k*4.2);
    float w=.006+.024*tl;
    float3 c=lerp(float3(.03,.22,1.),float3(.45,.95,1.6),tl);
    float m=sat((fi(w)-d)/PX+.5);
    over(c*(.3+1.6*tl)+((float3)(1.4))*pow(tl,8.),m*sat(tl*1.5));
    glow(c*tl*tl*.0060/(d+.016)*ss(.2,.0,d));
    float2 h=float2(cos(-T*1.25),sin(-T*1.25))*R;
    float q=length(p-h);
    over(float3(1.7,1.8,1.9),sat((.031-q)/PX+.5));
    glow(float3(.35,.8,1.6)*.0016/(q*q+.003)*ss(.28,.0,q));
}
