#include "motion.h"
// Fixed 500 Hz replay, no desktop I/O. Two interleaved traces.
void ob_preview(int opts,float *trace){
    Filter f;
    reset(&f,0,0);
    int prev=0,raw=0;
    for(int i=0;i<192;i++){
        int x=(int)round(12*sin(i*.045)+2.2*sin(i*.9)+1.5*sin(i*1.9));
        int p=prev+x-raw,t[2];
        smooth(&f,x,0,.004,opts,t);
        prev=constrain_axis(t[0],prev,p,x,reach_of(opts));
        trace[2*i]=(float)x;
        trace[2*i+1]=(float)prev;
        raw=x;
    }
}
