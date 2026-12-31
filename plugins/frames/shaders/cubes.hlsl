void frame(float2 p) {
    float R=1.108,rows=PX>.02?3.:4.,N=PX>.02?116.:160.;
    float cs=TAU*R/N;
    float gx=a/TAU*N,gy=(r-R)/cs+rows*.5;
    if(gy<0.||gy>rows) {
        over(((float3)(.01)),ed(R,cs*rows*.5+.004));
        return;
    }
    float i=mod(floor(gx),N),j=floor(gy);
    float h=h2(float2(i+3.,j+7.)),b=mod(floor(i/8.),20.);
    float top=rows-1.;
    float3 c;
    float gr=step(top-step(.62,h1(i+5.)),j);
    float3 di=lerp(float3(.13,.058,.022),float3(.26,.125,.052),floor(h*4.)/3.),st=lerp(((float3)(.085)),float3(.19,.19,.20),floor(h*4.)/3.);
    float isS=step(.55,h1(b+30.));
    c=lerp(di,st,isS);
    c=lerp(c,lerp(float3(.045,.20,.018),float3(.15,.42,.05),floor(h*4.)/3.),gr);
    float o=step(.60,h1(b+60.))*isS*(1.-gr);
    float ore=o*step(.60,h2(float2(i*1.7+1.,j*2.3+4.)));
    float k=floor(h1(b+90.)*3.);
    float3 oc=k<1.?float3(.10,.95,.95):k<2.?float3(1.3,.08,.05):float3(1.2,.80,.08);
    float tw=.45+.85*pow(.5+.5*sin(T*1.7+b*2.1),3.);
    c=lerp(c,oc*tw,ore);
    float s=dan(a,-T*.6);
    c*=.85+.75*exp(-s*s*5.);
    over(c,ed(R,cs*rows*.5));
    glow(oc*o*tw*.07);
}
