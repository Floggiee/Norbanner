void frame(float2 p) {
    float x=(r-1.105)/.072;
    float ph=a/TAU*2.+.30*sin(a*2.+T*.5)+x*.16+T*.09+.18*fb3(float3(u*2.,T*.12));
    float3 c=.5+.5*cos(TAU*(ph+float3(0,.33,.67)));
    c=lerp(((float3)(dot(c,((float3)(.33))))),c,.72);
    c=c*c*(.30+.95*abanico(T*.35))+.07+((float3)(.5))*pow(abs(cos(a-T*.35)),30.);
    over(c,ed(1.105,.072));
    hilo(1.182,.009,((float3)(.9)));
    hilo(1.030,.009,((float3)(.9)));
}
