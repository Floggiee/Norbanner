void frame(float2 p) {
    float N=PX>.02?56.:84.,R=1.11,cs=TAU*R/N;
    float rows=PX>.02?1.:2.;
    cs=PX>.02?.112:cs;
    float gx=a/TAU*N,gy=(r-R)/cs+rows*.5;
    over(float3(.010,.011,.020),ed(R,cs*rows*.5+.010));
    float i=mod(floor(gx),N),j=floor(gy);
    float t=frac(T*.13),fill=min(t/.78,1.);
    float ord=(i+j*1.5+floor(h1(floor(i/4.))*4.))/(N+5.);
    float2 f=float2(frac(gx),frac(gy))-.5;
    float in_=step(0.,gy)*step(gy,rows);
    float m=max(abs(f.x)*(TAU*R/N)/cs,abs(f.y));
    float pc=floor((i+j*2.)/4.);
    float h=floor(h1(pc)*6.);
    float3 c=h<1.?float3(.02,.55,.85):h<2.?float3(.95,.58,.03):h<3.?float3(.42,.08,.80):h<4.?float3(.08,.60,.12):h<5.?float3(.90,.07,.07):float3(.06,.16,.85);
    float bev=ss(.30,.36,m);
    float li=1.+bev*(f.y>abs(f.x)?.9:(f.y<-abs(f.x)?-.55:(f.x<0.?.25:-.25)));
    float on=step(ord,fill);
    float edg=sat((.465-m)*cs/PX+.5);
    float fresh=on*exp(-(fill-ord)*26.);
    float fin=ss(.80,.84,t)*ss(1.,.90,t);
    float wip=step(.90+.10*0.,t);
    on*=1.-ss(.90,.99,t);
    over(float3(.030,.034,.055),edg*in_*.8);
    over(c*li*.75+((float3)(.8))*fresh+((float3)(1.1))*fin*(.6+.4*sin(T*24.)),edg*in_*on);
    filo(R+cs*rows*.5+.012,.006,float3(.40,.42,.52));
    filo(R-cs*rows*.5-.012,.006,float3(.40,.42,.52));
}
