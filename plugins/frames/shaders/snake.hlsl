void frame(float2 p) {
    const float P=12.;
    float N=P*8.,R=1.115,cs=TAU*R/N;
    float gx=a/TAU*N,gy=(r-R)/cs+1.5;
    over(float3(.010,.022,.010),ed(R,cs*1.72));
    float i=mod(floor(gx),N),j=floor(gy);
    if(j>=0.&&j<3.) {
        float k=mod(i,8.),b=floor(i/8.);
        float id=-1.;
        if(j<.5)id=k<3.5?k:(k>6.5?11.:-1.);
        else if(j<1.5)id=k==3.?4.:(k==7.?10.:-1.);
        else id=k==3.?5.:(k>3.5?k+2.:-1.);
        if(id>=6.&&k==7.&&j>1.5)id=9.;
        float tot=P*12.;
        float2 f=float2(frac(gx),frac(gy))-.5;
        float s=sat((.42-max(abs(f.x),abs(f.y)))*cs/PX+.5);
        over(float3(.020,.045,.020),s*.8);
        if(id>=0.) {
            float pos=b*12.+id;
            float hd=floor(mod(T*11.,tot));
            float lag=mod(hd-pos,tot);
            if(lag<46.) {
                float3 c=lerp(float3(.30,1.0,.12),float3(.02,.32,.07),lag/46.);
                if(lag<1.)c=float3(.95,1.4,.5);
                over(c,s);
                glow(c*.06);
            }
            else if(mod(pos,18.)==9.) {
                float bl=.7+.3*sin(T*6.);
                over(float3(1.4,.10,.05)*bl,s);
            }
        }
    }
    filo(R+cs*1.75,.006,float3(.20,.42,.18));
    filo(R-cs*1.75,.006,float3(.20,.42,.18));
}
