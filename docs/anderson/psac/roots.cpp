#include <chrono>
#include <memory>
#include <psac/examples/treecontraction.hpp>

int main(int argc,char** argv){
  if(argc!=2 || parlay::num_workers()!=1) return 1;
  const bool contract=std::string(argv[1])=="psac";
  int n,q;
  std::cin>>n>>q;
  std::vector<int> initial(n),queries(q),parent;
  for(auto& p:initial) std::cin>>p;
  for(auto& v:queries) std::cin>>v;
  std::unique_ptr<DynamicTree<2>> tree;
  for(int step=0;step<=32;step++){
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
    std::cout<<ns<<"\n";
  }
}
