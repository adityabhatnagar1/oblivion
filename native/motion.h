#pragma once
#include "filter.h"

// Input positions follow the V3 virtual raw path. Only call on physical motion.
// opts = 1 + preset, strength in bits 8..14, prediction in bit 16.
static int reach_of(int o){int r=(o>>17)&127;return r<1?1:r;}
static double cutoff_of(int o){return 24*pow(.1,((o>>24)&127)/100.);}
static void smooth(Filter *f,int x,int y,double dt,int opts,int result[2]){
    int strength=(opts>>8)&127;
    double out[2], raw[2]={x,y};
    int fresh=f->fresh || dt>.024;
    step(f,x,y,dt,cutoff_of(opts),reach_of(opts),out);
    for(int i=0;i<2;i++){
        double lag=out[i]-raw[i];
        if((opts&65536) && !fresh){
            // Lead by up to 12 ms of velocity, only to cancel lag, never overshoot raw.
            double nl=lag+f->a[i].velocity*.012;
            lag=nl*lag<0?0:nl;
        }
        result[i]=(int)round(raw[i]+lag*(strength*.01));
    }
}
// Bound both virtual displacement and the change to the proposed Windows event.
// Never start a stationary axis or reverse a physical delta.
static int constrain_axis(int target,int prev,int proposed,int raw,int cap){
    int lo=proposed-cap,hi=proposed+cap;
    if(raw-cap>lo)lo=raw-cap;
    if(raw+cap<hi)hi=raw+cap;
    if(proposed>=prev && lo<prev)lo=prev;
    if(proposed<=prev && hi>prev)hi=prev;
    return lo>hi?proposed:target<lo?lo:target>hi?hi:target;
}

// Change coordinates without feeding injected motion into the speed estimate.
static inline void translate_history(Filter *f,int dx,int dy){
    for(int i=0;i<2;i++){
        double d=i?dy:dx;
        f->a[i].raw+=d;
        f->a[i].euro+=d;
        f->a[i].k+=d;
    }
}
