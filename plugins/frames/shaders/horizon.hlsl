void frame(float2 p) {
    float o=ss(1.-PX,1.+PX,r);
    float d=max(r-1.03,0.);
    float2 v=rt(-T*.5/(1.+d*2.),u);
    float n=fb3(float3(v*2.2,r*26.)),m=fb3(float3(v*4.5,r*60.+4.));
    float dop=.42+.75*pow(.5+.5*cos(a-2.7),1.6);
    float b=exp(-d*13.)*(.30+1.15*ss(.30,.72,n)+.35*m)*dop;
    float3 c=lerp(float3(1.0,.06,.002),float3(1.7,.62,.14),sat(b*1.1));
    glow(c*b*1.2*o*ss(.27,.15,d));
    over(((float3)(0)),ss(.008,.0,abs(r-1.022))*.5);
    float k=abs(r-1.010);
    over(float3(1.7,1.35,.95)*(.45+dop),sat((fi(.0065)-k)/PX+.5)*.95);
}
