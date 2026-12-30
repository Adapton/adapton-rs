#include <algorithm>
#include <chrono>
#include <iostream>
#include <memory>
#include <numeric>
#include <psac/examples/listcontraction.hpp>
#ifdef STATIC_REPLAY
#include "static_list.hpp"
#endif
int main(int argc,char**argv){
#ifdef STATIC_REPLAY
  if(argc==2 && std::string(argv[1])=="masks"){
    std::mt19937 gen(4004);
    for(int i=0;i<176;i++) std::cout<<(gen()>>1)<<" ";
    return 0;
  }
  const bool audit=argc==3 && std::string(argv[2])=="audit";
#else
  const bool audit=false;
#endif
  const bool ranges=argc==3 && std::string(argv[2])=="--ranges";
  if((argc!=2 && !ranges && !audit) || parlay::num_workers()!=1) return 1;
  std::string mode=argv[1];
  int n,w;
  std::cin>>n>>w;
  std::vector<unsigned char> bytes(n*w);
  for(int i=0;i<n*w;i++) bytes[i]=(i*37+i/251)%251;
  for(int run=0;run<2;run++){
    std::vector<int> sums,next;
    std::unique_ptr<DynamicSequence> seq;
#ifdef STATIC_REPLAY
    std::unique_ptr<Seq> fresh;
#endif
    using Clock=std::chrono::steady_clock;
    std::vector<std::pair<std::vector<int>,long long>> out;
    auto sum=[&](int i){return std::accumulate(bytes.begin()+i*w,bytes.begin()+(i+1)*w,0);};
    for(int step=0;step<=32;step++){
      int head,k;
      std::cin>>head>>k;
      std::vector<int> cuts;
      std::vector<std::pair<int,int>> joins,edits;
      for(int h=0;h<k;h++){
        int i,j;
        std::cin>>i>>j;
        edits.emplace_back(i,j);
        if(j==n) cuts.push_back(i);
        else joins.emplace_back(i,j);
      }
      int q=1;
      if(ranges) std::cin>>q;
      std::vector<std::pair<int,int>> queries(q,{head,n/2-1});
      if(ranges) for(auto& [a,b]:queries) std::cin>>a>>b;
      std::vector<int> answers;
      answers.reserve(q);
      auto t=Clock::now();
      if(!step){
        if(mode!="fresh") for(int i=0;i<n;i++) sums.push_back(sum(i));
#ifdef STATIC_REPLAY
        if(mode=="seq"){
          fresh=std::make_unique<Seq>(sums);
          std::mt19937 gen(4004);
          for(auto& x:fresh->randomness) x=gen()>>1;
        }else
#endif
        if(mode=="psac"){
          seq=std::make_unique<DynamicSequence>(sums);
          std::mt19937 gen(4004);
          for(auto& x:seq->randomness) x=gen()>>1;
          seq->go();
        }else{
          next.resize(n);
          std::iota(next.begin(),next.end(),1);
        }
      }
#ifdef STATIC_REPLAY
      if(fresh){
        for(int u:cuts){
          fresh->L(0,fresh->R(0,u))=-1;
          fresh->R(0,u)=-1;
        }
        for(auto [u,v]:joins){
          fresh->R(0,u)=v;
          fresh->L(0,v)=u;
        }
        fresh->list_contraction(false);
        for(auto [a,b]:queries) answers.push_back(fresh->query(a,b));
        if(audit) for(int u=0;u<n;u++){
          int d=fresh->D[u];
          answers.insert(answers.end(),{d,fresh->L(d,u),fresh->R(d,u),fresh->P(d,u)});
        }
      }else
#endif
      if(seq){
        if(step){
          seq->batch_split(cuts);
          seq->batch_join(joins);
          seq->update();
        }
        for(auto [a,b]:queries) answers.push_back(seq->query(a,b));
        psac::GarbageCollector::run();
      }else{
        for(auto [i,j]:edits) next[i]=j;
        std::vector<int> index;
        if(mode=="index"){
          index.resize(n);
          int total=0;
          for(int i=head;i<n;i=next[i]) index[i]=(total+=sums[i]);
        }
        for(auto [a,b]:queries){
          if(mode=="index"){
            answers.push_back(index[b]+sums[a]-index[a]);
            continue;
          }
          int answer=0;
          for(int i=a;;i=next[i]){
            answer+=mode=="fresh"?sum(i):sums[i];
            if(i==b) break;
          }
          answers.push_back(answer);
        }
      }
      out.emplace_back(std::move(answers),std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now()-t).count());
    }
    for(auto& [a,t]:out){
      for(int v:a) std::cout<<v<<" ";
      std::cout<<t<<"\n";
    }
  }
}
