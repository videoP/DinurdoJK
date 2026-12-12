#pragma once
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <vector>
#include <unordered_map>
#include <fstream>
#include "efx-presets.h"
using std::min; using std::max; using std::clamp;
using schar = signed char;
#define PI 3.14159265358979323846f
#define loopi(n) for(int i=0;i<int(n);++i)
#define loopj(n) for(int j=0;j<int(n);++j)
#define loopk(n) for(int k=0;k<int(n);++k)
#define loopv(v) loopi((v).length())
#define VAR(n,l,v,h) static thread_local int n=v
#define VARP VAR
#define FVAR(n,l,v,h) static thread_local float n=v
#define FVARP FVAR
#define CON_DEBUG 0
#define RAY_POLY 0
static inline void conoutf(int, const char*, ...) {}
struct vec { float x=0,y=0,z=0; vec()=default; vec(float a,float b,float c):x(a),y(b),z(c){} float& operator[](int i){return i==0?x:i==1?y:z;} float operator[](int i)const{return i==0?x:i==1?y:z;} vec& add(vec a){x+=a.x;y+=a.y;z+=a.z;return *this;} vec& sub(vec a){x-=a.x;y-=a.y;z-=a.z;return *this;} vec& mul(float a){x*=a;y*=a;z*=a;return *this;} vec& div(float a){return mul(1/a);} float squaredist(vec a)const{return vec(*this).sub(a).squaredlen();} float squaredlen()const{return x*x+y*y+z*z;} float dist(vec a)const{return sqrtf(squaredist(a));} float magnitude()const{return sqrtf(squaredlen());} bool iszero()const{return x==0&&y==0&&z==0;} vec& safenormalize(){float m=magnitude();if(m>0)div(m);return *this;} vec& normalize(){return safenormalize();} };
struct ivec { int x=0,y=0,z=0; ivec()=default; ivec(int a,int b,int c):x(a),y(b),z(c){} int& operator[](int i){return i==0?x:i==1?y:z;} int operator[](int i)const{return i==0?x:i==1?y:z;} bool operator==(const ivec& a)const{return x==a.x&&y==a.y&&z==a.z;} ivec& add(ivec a){x+=a.x;y+=a.y;z+=a.z;return *this;} ivec& mul(int a){x*=a;y*=a;z*=a;return *this;} };
struct coordhash { size_t operator()(const ivec& p)const{return uint32_t(p.x)*73856093u ^ uint32_t(p.y)*19349663u ^ uint32_t(p.z)*83492791u;} };
template<class K,class V> struct hashtable { std::unordered_map<K,V,coordhash> a; explicit hashtable(int n){a.reserve(n);} V* access(const K& k){auto i=a.find(k);return i==a.end()?nullptr:&i->second;} V& operator[](const K& k){return a[k];} void clear(){a.clear();} };
template<class T> struct vector { std::vector<T> a; int length()const{return int(a.size());} bool empty()const{return a.empty();} bool inrange(int i)const{return i>=0&&i<length();} T& operator[](int i){return a[i];} const T& operator[](int i)const{return a[i];} T& add(){a.emplace_back();return a.back();} T& add(const T& v){a.push_back(v);return a.back();} T pop(){T v=a.back();a.pop_back();return v;} T& last(){return a.back();} void setsize(int n){a.resize(n);} void sort(){std::sort(a.begin(),a.end());} void reverse(){std::reverse(a.begin(),a.end());} static bool compare(const T& a,const T& b){return heapscore(a)>heapscore(b);} void addheap(const T& v){a.push_back(v);std::push_heap(a.begin(),a.end(),compare);} T removeheap(){std::pop_heap(a.begin(),a.end(),compare);return pop();} };
struct stream { std::fstream f; size_t read(void* p,size_t n){f.read(static_cast<char*>(p),n);return size_t(f.gcount());} template<class T> void putlil(T v){f.write(reinterpret_cast<const char*>(&v),sizeof(v));} int getchar(){return f.get();} void putchar(int c){f.put(char(c));} };
template<class T> T lilswap(T v){return v;} // supported Windows x64 / little-endian hosts
struct Camera { vec o; }; static thread_local Camera camera; static thread_local Camera* camera1=&camera; static thread_local int totalmillis=0;
static thread_local ivec grid_min,grid_max;
using Ray = float(*)(void*,const float*,const float*,float);
static thread_local Ray trace_ray=nullptr; static thread_local void* trace_user=nullptr;
static inline float acousticRaycube(const vec& o,const vec& ray,float radius,int){float a[3]={o.x,o.y,o.z},b[3]={ray.x,ray.y,ray.z};return trace_ray(trace_user,a,b,radius);}
static inline bool insideworld(const vec& p){return p.x>=grid_min.x*32.f&&p.x<(grid_max.x+1)*32.f&&p.y>=grid_min.y*32.f&&p.y<(grid_max.y+1)*32.f&&p.z>=grid_min.z*32.f&&p.z<(grid_max.z+1)*32.f;}
struct AcousticSourceInfo { vec apparent; float occlusion=0,virtualGain=0,virtualGainHF=1; bool path=false; };
