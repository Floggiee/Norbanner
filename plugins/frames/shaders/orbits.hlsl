void bola(float2 p,float R,float b,float3 f,float3 g) {
    float2 q=p-float2(cos(b),sin(b))*R;
    float s=max(.040,PX*1.9),d=length(q);
    glow(g*.0009/(d*d+.0022)*ss(.2,.0,d));
    float2 v=q/s;
    float z=1.-dot(v,v);
    if(z>-.3) {
        float3 n=float3(v,sqrt(max(z,0.)));
        over(env(refl(n))*f+f*.22+g*.25*(1.-n.z),sat((s-d)/PX+.5));
    }
}
void frame(float2 p) {
    float b=T*.9,c=-T*.62+2.;
    hilo(1.075,.009,float3(.75,.77,.82));
    hilo(1.190,.009,float3(.75,.77,.82));
    float s=mod(b-a,TAU)/TAU,z=mod(a-c,TAU)/TAU;
    glow(float3(1.4,.62,.12)*exp(-s*6.)*sat((fi(.011)-abs(r-1.075))/PX+.5));
    glow(float3(.12,.62,1.5)*exp(-z*6.)*sat((fi(.011)-abs(r-1.190))/PX+.5));
    bola(p,1.075,b,float3(1.05,.68,.28),float3(1.4,.55,.1));
    bola(p,1.190,c,float3(.75,.86,1.),float3(.1,.55,1.4));
}
