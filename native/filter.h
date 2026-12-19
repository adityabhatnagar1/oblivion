#include <math.h>
typedef struct { double raw, euro, k, velocity; } Axis;
typedef struct { Axis a[2]; double variance; int fresh; } Filter;
static double clip(double x,double lo,double hi){return x<lo?lo:x>hi?hi:x;}
static double alpha(double dt,double hz){double t=6.283185307179586*hz*dt;return t/(1+t);}
static void reset(Filter *f,int x,int y){
 *f=(Filter){.a={{x,x,x,0},{y,y,y,0}},.variance=.12,.fresh=1};
}
// Pull a stage back so it never trails raw by more than `reach` px (2D length).
static void tether(Filter *f,int stage,double reach){
 double dx=(stage?f->a[0].k:f->a[0].euro)-f->a[0].raw,dy=(stage?f->a[1].k:f->a[1].euro)-f->a[1].raw;
 double len=sqrt(dx*dx+dy*dy);
 if(len>reach && len>0){
  double s=reach/len;
  if(stage){f->a[0].k=f->a[0].raw+dx*s;f->a[1].k=f->a[1].raw+dy*s;}
  else{f->a[0].euro=f->a[0].raw+dx*s;f->a[1].euro=f->a[1].raw+dy*s;}
 }
}
// Two cascaded low-passes (euro -> k). Cutoff `hz` rises gently with speed.
static void step(Filter *f,double x,double y,double dt,double hz,double reach,double out[2]){
 double pos[]={x,y},speed2=0;
 if(dt>.024||f->fresh){reset(f,(int)x,(int)y);f->fresh=0;out[0]=x;out[1]=y;return;}
 dt=clip(dt,.000125,.024);
 for(int i=0;i<2;i++){
  Axis *a=f->a+i;
  a->velocity+=alpha(dt,18)*((pos[i]-a->raw)/dt-a->velocity);
  speed2+=a->velocity*a->velocity;
  a->raw=pos[i];
 }
 double g=alpha(dt,hz*(1+sqrt(speed2)/2500.));
 for(int i=0;i<2;i++){
  Axis *a=f->a+i;
  a->euro+=g*(a->raw-a->euro);
  a->k+=g*(a->euro-a->k);
 }
 tether(f,0,reach);tether(f,1,reach);
 out[0]=f->a[0].k;out[1]=f->a[1].k;
}