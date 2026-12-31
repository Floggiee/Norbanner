void frame(float2 p) {
    float R=1.105,w=.075,x=(r-R)/w;
    float3 c=float3(.010,.010,.012)+float3(.13,.14,.16)*abanico(T*.18)*.55;
    over(c,ed(R,w));
    float h=PI/2.-T*.55;
    for(int k=0;k<2;k++) {
        float N=k==0?60.:12.;
        float q=(frac(a/TAU*N+.5)-.5)*TAU/N*R,id=floor(a/TAU*N+.5)*TAU/N;
        float hw=k==0?.0055:.012,l=k==0?.028:.048;
        float m=(k==0&&PX>.02?0.:1.)*sat((fi(hw)-abs(q))/PX+.5)*sat((l-abs(r-R-(k==0?.018:.0)))/PX+.5);
        float lag=mod(id-h,TAU)/TAU;
        float b=exp(-lag*9.);
        over(lerp(float3(.42,.43,.45),float3(2.2,.55,.04),b)*(1.+b),m);
    }
    hilo(1.187,.014,float3(.90,.91,.94));
    hilo(1.024,.009,float3(.90,.91,.94));
    float2 q=p-float2(cos(h),sin(h))*R;
    float d=length(q);
    glow(float3(1.6,.32,.02)*.0007/(d*d+.0018)*ss(.18,.0,d));
    over(float3(2.2,.62,.06),sat((max(.026,PX*1.7)-d)/PX+.5));
}
