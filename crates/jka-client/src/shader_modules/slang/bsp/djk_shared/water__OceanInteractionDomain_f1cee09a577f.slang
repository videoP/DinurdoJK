
struct OceanInteractionDomain {
    float4 region;
    float4 bounds;
    float4 controls;
    float4 identity;
};

struct OceanInteractionDomains {
    OceanInteractionDomain domains[4];
};

struct CoastalParams {
    float4 grid;
    uint4 control;
    float4 limits;
};

struct CoastalPresentation {
    float4 previous;
    float4 current;
    float4 slopes;
    float4 accounting;
};
