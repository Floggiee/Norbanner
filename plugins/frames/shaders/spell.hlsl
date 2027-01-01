void frame(float2 p) {
    float o=ss(1.-PX,1.+PX,r);
    float d=abs(r-1.045);
    glow(float3(1.7,.20,.008)*(.0060/(d+.012))*ss(.2,.0,d)*(.55+.9*fb3(float3(rt(T*1.6,u)*4.,T)))*o);
    for(int k=0;k<5;k++) {
        float f=float(k),N=26.+f*7.;
        float g=a/TAU*N+T*(3.6+f*.9);
        float i=mod(floor(g),N),q=frac(g);
        float life=frac(T*(.7+.1*f)+h1(i+f*60.));
        float R=1.03+.02*f+.14*life*h1(i*3.+f)-q*.022;
        float w=max(.0055,PX*.6);
        float b=(1.-life)*pow(q,1.6)*step(.25,h1(i*5.+f*11.));
        glow(lerp(float3(1.8,.16,.004),float3(2.,.85,.20),pow(q,5.))*b*(1.5-.8*chico())*sat((w-abs(r-R))/PX+.5)*o*1.1);
    }
    over(float3(1.9,.80,.16),sat((fi(.008)-d)/PX+.5)*.8);
}
