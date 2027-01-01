void frame(float2 p) {
    float R=1.108,w=.078,x;
    float3 n=tor(R,w,x);
    float3 c=float3(.006,.006,.009)+env(refl(n))*(.045+.75*pow(1.-n.z,2.6));
    float s=.55+.45*sin(a-T*.6);
    c+=float3(.38,.06,1.2)*pow(sat(-x),3.)*(.35+1.5*s);
    c+=float3(.05,.25,1.)*pow(sat(x),5.)*(1.-s)*.6;
    over(c,ed(R,w));
    glow(float3(.40,.08,1.4)*(.25+s)*ss(.008+PX*1.6,.0,abs(r-1.022))*.9);
}
