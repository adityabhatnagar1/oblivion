#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include "motion.h"
int main(void){
    Filter base,shifted;
    reset(&base,10,20);
    int original[2],translated[2];
    for(int i=0;i<5000;i++){
        int x=10+i%25,y=20+i%37;
        shifted=base;
        translate_history(&shifted,11,29);
        smooth(&base,x,y,.002,2+(60<<8)+65536,original);
        smooth(&shifted,x+11,y+29,.002,2+(60<<8)+65536,translated);
        assert(translated[0]==original[0]+11 && translated[1]==original[1]+29);
    }
    puts("5000 translated-history checks passed");
    int changed=0;
    for(int hz=125;hz<=1000;hz*=2){
        clock_t start=clock();
        int count=0;
        for(int m=1;m<=3;m++)for(int s=0;s<=100;s+=5){
            Filter f;
            reset(&f,0,0);
            int x=0,y=0,prev[2]={0},raw[2]={0};
            for(int i=0;i<20000;i++){
                int dx=rand()%5-2,dy=rand()%5-2;
                if(i%53==0)dx=35;
                if(!dx&&!dy)continue;
                x+=dx;y+=dy;
                int a[2],b[2],opts=m+(s<<8);
                double dt=i%311?1.0/hz:.04;
                Filter twin=f;
                smooth(&f,x,y,dt,opts,a);
                smooth(&twin,x,y,dt,opts+65536,b);
                count+=2;
                raw[0]=x;raw[1]=y;
                for(int j=0;j<2;j++){
                    int d=j?dy:dx,p=prev[j]+d;
                    changed+=a[j]!=b[j];
                    if(!s || dt>.024)assert(a[j]==raw[j] && b[j]==raw[j]);
                    if(!s)assert(p==raw[j]);
                    assert(abs(b[j]-raw[j])<=abs(a[j]-raw[j]));
                    int q=constrain_axis(i%2?a[j]:b[j],prev[j],p,raw[j],m);
                    assert(abs(q-p)<=m && abs(q-raw[j])<=m);
                    assert(d?((q-prev[j])*d>=0):q==prev[j]);
                    prev[j]=q;
                }
            }
        }
        printf("%d Hz  %d updates  %.3f us/update, batch mean including checks\n",
               hz,count,1e6*(clock()-start)/CLOCKS_PER_SEC/count);
    }
    assert(changed>0);
    printf("Prediction changed %d rounded axis results\n",changed);
    return 0;
}
