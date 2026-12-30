#include <algorithm>
#include <chrono>
#include <iostream>
#include <memory>
#include <numeric>
#include <psac/examples/listcontraction.hpp>
int main(int argc,char**argv){
  if(argc!=2 || parlay::num_workers()!=1) return 1;
  std::string mode=argv[1];
  int n,w;
  std::cin>>n>>w;
  std::vector<unsigned char> bytes(n*w);
  for(int i=0;i<n*w;i++) bytes[i]=(i*37+i/251)%251;
  for(int run=0;run<2;run++){
    std::vector<int> sums,next;
    std::unique_ptr<DynamicSequence> seq;
    using Clock=std::chrono::steady_clock;
    std::vector<std::pair<int,long long>> out;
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
      auto t=Clock::now();
      if(!step){
        if(mode!="fresh") for(int i=0;i<n;i++) sums.push_back(sum(i));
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
      int answer=0;
      if(seq){
        if(step){
          seq->batch_split(cuts);
          seq->batch_join(joins);
          seq->update();
        }
        answer=seq->query(head,n/2-1);
        psac::GarbageCollector::run();
      }else{
        for(auto [i,j]:edits) next[i]=j;
        for(int i=head;;i=next[i]){
          answer+=mode=="fresh"?sum(i):sums[i];
          if(i==n/2-1) break;
        }
      }
      out.emplace_back(answer,std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now()-t).count());
    }
    for(auto [a,t]:out) std::cout<<a<<" "<<t<<"\n";
  }
}
