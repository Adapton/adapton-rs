#include <chrono>
#include <memory>
#include <psac/examples/treecontraction.hpp>

int main(int argc,char** argv){
  if((argc!=2 && argc!=3) || parlay::num_workers()!=1) return 1;
  const bool contract=std::string(argv[1])=="psac";
  int n,q;
  std::cin>>n>>q;
  std::vector<int> initial(n),queries(q),parent;
  for(auto& p:initial) std::cin>>p;
  for(auto& v:queries) std::cin>>v;
  const bool matched=argc==3;
  const bool audit=matched && std::string(argv[2])=="audit";
  std::vector<int> masks;
  if(matched){
    masks.resize(4*log2(n)+16);
    for(auto& m:masks) std::cin>>m;
  }
  std::unique_ptr<DynamicTree<2>> tree;
  const int steps=matched && std::string(argv[2])=="long" ? 256 : 32;
  for(int step=0;step<=steps;step++){
    std::vector<std::pair<int,int>> cuts;
    std::vector<std::pair<int,std::vector<int>>> links;
    if(step) for(int i=0;i<2;i++){
      int v,p,r;
      std::cin>>v>>p>>r;
      cuts.emplace_back(p,v);
      links.push_back({r,{v}});
    }
    std::vector<int> answers;
    answers.reserve(q);
    auto t=std::chrono::steady_clock::now();
    if(contract){
      if(!step){
        std::vector<std::vector<int>> adj(n);
        for(int i=0;i<n;i++) if(initial[i]!=i) adj[initial[i]].push_back(i);
        tree=std::make_unique<DynamicTree<2>>(n,adj);
        std::mt19937 gen(4010);
        for(auto& x:tree->randomness) x=gen()>>1;
        if(matched) tree->randomness=masks;
        tree->go();
      }else{
        tree->batch_cut(cuts);
        tree->batch_link(links);
        tree->update();
      }
      for(int v:queries) answers.push_back(tree->find_rep(v));
      psac::GarbageCollector::run();
    }else{
      if(!step) parent=initial;
      for(auto& [p,c]:links) parent[c[0]]=p;
      for(int v:queries){
        while(parent[v]!=v) v=parent[v];
        answers.push_back(v);
      }
    }
    auto ns=std::chrono::duration_cast<std::chrono::nanoseconds>(std::chrono::steady_clock::now()-t).count();
    for(int v:answers) std::cout<<v<<" ";
    if(audit) for(int v=0;v<n;v++){
      int r=tree->D[v];
      std::cout<<r<<" "<<tree->getP(r,v)<<" ";
    }
    std::cout<<ns<<"\n";
  }
}
