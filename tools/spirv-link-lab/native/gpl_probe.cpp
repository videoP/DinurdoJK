// Measure driver pipeline creation using captured game shader binaries. This
// probe creates no window and submits no draws.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#define VK_NO_PROTOTYPES
#include <vulkan/vulkan.h>
#include <algorithm>
#include <array>
#include <chrono>
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <map>
#include <sstream>
#include <stdexcept>
#include <string>
#include <vector>

namespace {
using Clock = std::chrono::steady_clock;

void check(VkResult result, const char* operation) {
    if (result != VK_SUCCESS) {
        throw std::runtime_error(std::string(operation) + " returned " + std::to_string(result));
    }
}

VkDescriptorType descriptor_type(const std::string& kind) {
    if (kind == "sampled_image") return VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE;
    if (kind == "sampler") return VK_DESCRIPTOR_TYPE_SAMPLER;
    if (kind == "uniform_buffer") return VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER;
    if (kind == "storage_buffer") return VK_DESCRIPTOR_TYPE_STORAGE_BUFFER;
    throw std::runtime_error("Unsupported descriptor " + kind);
}

struct Inputs {
    std::vector<std::filesystem::path> vertices, fragments;
    std::map<unsigned, std::vector<VkDescriptorSetLayoutBinding>> sets;
    std::vector<VkVertexInputAttributeDescription> attributes;
    uint32_t stride = 0;
};

Inputs load_manifest(const char* path) {
    std::ifstream file(path);
    if (!file) throw std::runtime_error("Could not open manifest");
    Inputs result;
    const VkFormat floats[] = {VK_FORMAT_R32_SFLOAT, VK_FORMAT_R32G32_SFLOAT,
        VK_FORMAT_R32G32B32_SFLOAT, VK_FORMAT_R32G32B32A32_SFLOAT};
    for (std::string line; std::getline(file, line);) {
        std::istringstream fields(line);
        std::string kind;
        std::getline(fields, kind, '\t');
        if (kind == "vs_main" || kind == "fs_main") {
            std::string source;
            std::getline(fields, source);
            auto& files = kind == "vs_main" ? result.vertices : result.fragments;
            files.push_back(std::filesystem::u8path(source));
        } else if (kind == "binding") {
            unsigned set, slot;
            std::string type;
            if (!(fields >> set >> slot >> type)) throw std::runtime_error("Invalid descriptor row");
            result.sets[set].push_back({slot, descriptor_type(type), 1,
                VK_SHADER_STAGE_VERTEX_BIT | VK_SHADER_STAGE_FRAGMENT_BIT, nullptr});
        } else if (kind == "attribute") {
            uint32_t location;
            std::string shape;
            if (!(fields >> location >> shape) || shape.empty() || shape.size() > 4
                || shape.find_first_not_of('f') != std::string::npos) {
                throw std::runtime_error("Unsupported vertex attribute");
            }
            result.attributes.push_back({location, 0, floats[shape.size() - 1], result.stride});
            result.stride += static_cast<uint32_t>(shape.size() * sizeof(float));
        } else {
            throw std::runtime_error("Unknown manifest row " + kind);
        }
    }
    if (result.vertices.empty() || result.fragments.empty() || result.sets.empty() || result.attributes.empty()) {
        throw std::runtime_error("Incomplete manifest");
    }
    return result;
}

std::vector<uint32_t> read_shader(const std::filesystem::path& path) {
    std::ifstream file(path, std::ios::binary | std::ios::ate);
    const auto size = static_cast<std::streamoff>(file.tellg());
    if (size < 20 || size % 4 != 0) throw std::runtime_error("Invalid shader file size");
    std::vector<uint32_t> words(static_cast<size_t>(size / 4));
    file.seekg(0).read(reinterpret_cast<char*>(words.data()), size);
    if (!file || words[0] != 0x07230203) throw std::runtime_error("Could not read SPIR-V shader");
    return words;
}
}  // namespace

int main(int argc, char** argv) try {
    if ((argc != 3 && argc != 4) || (std::string(argv[2]) != "monolithic" && std::string(argv[2]) != "library")) {
        throw std::runtime_error("Usage: djk_vulkan_gpl_probe MANIFEST monolithic|library [CACHE_FILE]");
    }
    const bool use_libraries = std::string(argv[2]) == "library";
    const Inputs inputs = load_manifest(argv[1]);
    const HMODULE loader = LoadLibraryExW(L"vulkan-1.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    if (!loader) throw std::runtime_error("Could not load the Vulkan loader");
    const auto vkGetInstanceProcAddr = reinterpret_cast<PFN_vkGetInstanceProcAddr>(
        GetProcAddress(loader, "vkGetInstanceProcAddr"));
    if (!vkGetInstanceProcAddr) throw std::runtime_error("Could not load vkGetInstanceProcAddr");
    const auto vkCreateInstance = reinterpret_cast<PFN_vkCreateInstance>(vkGetInstanceProcAddr(nullptr, "vkCreateInstance"));
    VkApplicationInfo app{VK_STRUCTURE_TYPE_APPLICATION_INFO};
    app.pApplicationName = "DinurdoJK graphics pipeline library probe";
    app.apiVersion = VK_API_VERSION_1_3;
    VkInstanceCreateInfo instance_info{VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO};
    instance_info.pApplicationInfo = &app;
    VkInstance instance{};
    check(vkCreateInstance(&instance_info, nullptr, &instance), "vkCreateInstance");

#define INSTANCE_FN(name) const auto name = reinterpret_cast<PFN_##name>(vkGetInstanceProcAddr(instance, #name))
    INSTANCE_FN(vkEnumeratePhysicalDevices);
    INSTANCE_FN(vkGetPhysicalDeviceProperties2);
    INSTANCE_FN(vkGetPhysicalDeviceFeatures2);
    INSTANCE_FN(vkGetPhysicalDeviceQueueFamilyProperties);
    INSTANCE_FN(vkCreateDevice);
    INSTANCE_FN(vkGetDeviceProcAddr);
    INSTANCE_FN(vkDestroyInstance);
#undef INSTANCE_FN

    uint32_t device_count = 0;
    check(vkEnumeratePhysicalDevices(instance, &device_count, nullptr), "vkEnumeratePhysicalDevices");
    std::vector<VkPhysicalDevice> adapters(device_count);
    check(vkEnumeratePhysicalDevices(instance, &device_count, adapters.data()), "vkEnumeratePhysicalDevices");
    VkPhysicalDevice physical{};
    VkPhysicalDeviceGraphicsPipelineLibraryPropertiesEXT gpl_properties{
        VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_GRAPHICS_PIPELINE_LIBRARY_PROPERTIES_EXT};
    VkPhysicalDeviceProperties2 properties{VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PROPERTIES_2, &gpl_properties};
    for (const auto adapter : adapters) {
        vkGetPhysicalDeviceProperties2(adapter, &properties);
        if (properties.properties.deviceType == VK_PHYSICAL_DEVICE_TYPE_DISCRETE_GPU) {
            physical = adapter;
            break;
        }
    }
    if (!physical) throw std::runtime_error("No discrete Vulkan GPU found");
    VkPhysicalDeviceGraphicsPipelineLibraryFeaturesEXT gpl_features{
        VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_GRAPHICS_PIPELINE_LIBRARY_FEATURES_EXT};
    VkPhysicalDeviceFeatures2 supported{VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_FEATURES_2, &gpl_features};
    vkGetPhysicalDeviceFeatures2(physical, &supported);
    if (!gpl_features.graphicsPipelineLibrary || !gpl_properties.graphicsPipelineLibraryFastLinking) {
        throw std::runtime_error("Selected GPU does not advertise fast graphics pipeline linking");
    }
    std::printf("# GPU %s, driver %u, fast linking %u\n", properties.properties.deviceName,
        properties.properties.driverVersion, gpl_properties.graphicsPipelineLibraryFastLinking);

    uint32_t family_count = 0;
    vkGetPhysicalDeviceQueueFamilyProperties(physical, &family_count, nullptr);
    std::vector<VkQueueFamilyProperties> families(family_count);
    vkGetPhysicalDeviceQueueFamilyProperties(physical, &family_count, families.data());
    const auto graphics = std::find_if(families.begin(), families.end(), [](const auto& family) {
        return (family.queueFlags & VK_QUEUE_GRAPHICS_BIT) != 0;
    });
    if (graphics == families.end()) throw std::runtime_error("No graphics queue found");
    const float priority = 1.0f;
    VkDeviceQueueCreateInfo queue{VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO};
    queue.queueFamilyIndex = static_cast<uint32_t>(graphics - families.begin());
    queue.queueCount = 1;
    queue.pQueuePriorities = &priority;
    const char* extensions[] = {VK_EXT_GRAPHICS_PIPELINE_LIBRARY_EXTENSION_NAME, VK_KHR_PIPELINE_LIBRARY_EXTENSION_NAME};
    VkPhysicalDeviceFeatures features{};
    features.imageCubeArray = supported.features.imageCubeArray;
    VkDeviceCreateInfo device_info{VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO, &gpl_features};
    device_info.queueCreateInfoCount = 1;
    device_info.pQueueCreateInfos = &queue;
    device_info.enabledExtensionCount = 2;
    device_info.ppEnabledExtensionNames = extensions;
    device_info.pEnabledFeatures = &features;
    VkDevice device{};
    check(vkCreateDevice(physical, &device_info, nullptr, &device), "vkCreateDevice");

#define DEVICE_FN(name) const auto name = reinterpret_cast<PFN_##name>(vkGetDeviceProcAddr(device, #name))
    DEVICE_FN(vkCreateDescriptorSetLayout);
    DEVICE_FN(vkCreatePipelineLayout);
    DEVICE_FN(vkCreateRenderPass);
    DEVICE_FN(vkCreateShaderModule);
    DEVICE_FN(vkCreatePipelineCache);
    DEVICE_FN(vkGetPipelineCacheData);
    DEVICE_FN(vkDestroyPipelineCache);
    DEVICE_FN(vkCreateGraphicsPipelines);
    DEVICE_FN(vkDestroyPipeline);
    DEVICE_FN(vkDestroyShaderModule);
    DEVICE_FN(vkDestroyRenderPass);
    DEVICE_FN(vkDestroyPipelineLayout);
    DEVICE_FN(vkDestroyDescriptorSetLayout);
    DEVICE_FN(vkDestroyDevice);
#undef DEVICE_FN

    VkPipelineCache disk_cache{};
    if (argc == 4) {
        std::ifstream file(argv[3], std::ios::binary | std::ios::ate);
        std::vector<char> input;
        if (file) {
            const auto length = static_cast<std::streamoff>(file.tellg());
            if (length < 0 || length > 256 * 1024 * 1024) throw std::runtime_error("Invalid cache length");
            input.resize(static_cast<size_t>(length));
            file.seekg(0).read(input.data(), length);
            if (!file) throw std::runtime_error("Could not read pipeline cache");
        }
        VkPipelineCacheCreateInfo info{VK_STRUCTURE_TYPE_PIPELINE_CACHE_CREATE_INFO};
        info.initialDataSize = input.size();
        info.pInitialData = input.data();
        check(vkCreatePipelineCache(device, &info, nullptr, &disk_cache), "load pipeline cache");
        std::printf("# cache input bytes %zu\n", input.size());
    }

    std::vector<VkDescriptorSetLayout> sets(inputs.sets.rbegin()->first + 1);
    for (unsigned i = 0; i < sets.size(); ++i) {
        VkDescriptorSetLayoutCreateInfo info{VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO};
        if (const auto found = inputs.sets.find(i); found != inputs.sets.end()) {
            info.bindingCount = static_cast<uint32_t>(found->second.size());
            info.pBindings = found->second.data();
        }
        check(vkCreateDescriptorSetLayout(device, &info, nullptr, &sets[i]), "descriptor layout");
    }
    VkPipelineLayoutCreateInfo layout_info{VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO};
    layout_info.setLayoutCount = static_cast<uint32_t>(sets.size());
    layout_info.pSetLayouts = sets.data();
    VkPipelineLayout layout{};
    check(vkCreatePipelineLayout(device, &layout_info, nullptr, &layout), "pipeline layout");

    std::array<VkAttachmentDescription, 2> attachments{};
    attachments[0].format = VK_FORMAT_B8G8R8A8_UNORM;
    attachments[1].format = VK_FORMAT_D32_SFLOAT;
    for (auto& attachment : attachments) {
        attachment.samples = VK_SAMPLE_COUNT_1_BIT;
        attachment.loadOp = VK_ATTACHMENT_LOAD_OP_DONT_CARE;
        attachment.storeOp = VK_ATTACHMENT_STORE_OP_DONT_CARE;
        attachment.stencilLoadOp = VK_ATTACHMENT_LOAD_OP_DONT_CARE;
        attachment.stencilStoreOp = VK_ATTACHMENT_STORE_OP_DONT_CARE;
        attachment.finalLayout = VK_IMAGE_LAYOUT_GENERAL;
    }
    VkAttachmentReference color_ref{0, VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL};
    VkAttachmentReference depth_ref{1, VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL};
    VkSubpassDescription subpass{};
    subpass.pipelineBindPoint = VK_PIPELINE_BIND_POINT_GRAPHICS;
    subpass.colorAttachmentCount = 1;
    subpass.pColorAttachments = &color_ref;
    subpass.pDepthStencilAttachment = &depth_ref;
    VkRenderPassCreateInfo pass_info{VK_STRUCTURE_TYPE_RENDER_PASS_CREATE_INFO};
    pass_info.attachmentCount = static_cast<uint32_t>(attachments.size());
    pass_info.pAttachments = attachments.data();
    pass_info.subpassCount = 1;
    pass_info.pSubpasses = &subpass;
    VkRenderPass pass{};
    check(vkCreateRenderPass(device, &pass_info, nullptr, &pass), "render pass");

    std::vector<VkShaderModule> modules;
    const auto shader_stage = [&](const std::filesystem::path& path, VkShaderStageFlagBits stage, const char* entry) {
        const auto words = read_shader(path);
        VkShaderModuleCreateInfo info{VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO};
        info.codeSize = words.size() * sizeof(uint32_t);
        info.pCode = words.data();
        VkShaderModule shader{};
        check(vkCreateShaderModule(device, &info, nullptr, &shader), "shader module");
        modules.push_back(shader);
        VkPipelineShaderStageCreateInfo result{VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO};
        result.stage = stage;
        result.module = shader;
        result.pName = entry;
        return result;
    };
    std::vector<VkPipelineShaderStageCreateInfo> vertices, fragments;
    for (const auto& path : inputs.vertices) vertices.push_back(shader_stage(path, VK_SHADER_STAGE_VERTEX_BIT, "vs_main"));
    for (const auto& path : inputs.fragments) fragments.push_back(shader_stage(path, VK_SHADER_STAGE_FRAGMENT_BIT, "fs_main"));

    VkVertexInputBindingDescription binding{0, inputs.stride, VK_VERTEX_INPUT_RATE_VERTEX};
    VkPipelineVertexInputStateCreateInfo vertex_input{VK_STRUCTURE_TYPE_PIPELINE_VERTEX_INPUT_STATE_CREATE_INFO};
    vertex_input.vertexBindingDescriptionCount = 1;
    vertex_input.pVertexBindingDescriptions = &binding;
    vertex_input.vertexAttributeDescriptionCount = static_cast<uint32_t>(inputs.attributes.size());
    vertex_input.pVertexAttributeDescriptions = inputs.attributes.data();
    VkPipelineInputAssemblyStateCreateInfo assembly{VK_STRUCTURE_TYPE_PIPELINE_INPUT_ASSEMBLY_STATE_CREATE_INFO};
    assembly.topology = VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST;
    VkViewport viewport{0, 0, 1280, 720, 0, 1};
    VkRect2D scissor{{0, 0}, {1280, 720}};
    VkPipelineViewportStateCreateInfo view{VK_STRUCTURE_TYPE_PIPELINE_VIEWPORT_STATE_CREATE_INFO};
    view.viewportCount = view.scissorCount = 1;
    view.pViewports = &viewport;
    view.pScissors = &scissor;
    VkPipelineRasterizationStateCreateInfo raster{VK_STRUCTURE_TYPE_PIPELINE_RASTERIZATION_STATE_CREATE_INFO};
    raster.polygonMode = VK_POLYGON_MODE_FILL;
    raster.cullMode = VK_CULL_MODE_BACK_BIT;
    raster.frontFace = VK_FRONT_FACE_COUNTER_CLOCKWISE;
    raster.lineWidth = 1;
    VkPipelineMultisampleStateCreateInfo samples{VK_STRUCTURE_TYPE_PIPELINE_MULTISAMPLE_STATE_CREATE_INFO};
    samples.rasterizationSamples = VK_SAMPLE_COUNT_1_BIT;
    VkPipelineDepthStencilStateCreateInfo depth{VK_STRUCTURE_TYPE_PIPELINE_DEPTH_STENCIL_STATE_CREATE_INFO};
    depth.depthTestEnable = depth.depthWriteEnable = VK_TRUE;
    depth.depthCompareOp = VK_COMPARE_OP_GREATER_OR_EQUAL;
    VkPipelineColorBlendAttachmentState attachment{};
    attachment.colorWriteMask = VK_COLOR_COMPONENT_R_BIT | VK_COLOR_COMPONENT_G_BIT | VK_COLOR_COMPONENT_B_BIT | VK_COLOR_COMPONENT_A_BIT;
    VkPipelineColorBlendStateCreateInfo blend{VK_STRUCTURE_TYPE_PIPELINE_COLOR_BLEND_STATE_CREATE_INFO};
    blend.attachmentCount = 1;
    blend.pAttachments = &attachment;

    VkGraphicsPipelineCreateInfo base{VK_STRUCTURE_TYPE_GRAPHICS_PIPELINE_CREATE_INFO};
    base.layout = layout;
    base.renderPass = pass;
    std::vector<VkPipeline> created;
    const auto create = [&](const VkGraphicsPipelineCreateInfo& info, const char* kind, size_t a, size_t b) {
        VkPipeline pipeline{};
        const auto start = Clock::now();
        const auto result = vkCreateGraphicsPipelines(device, disk_cache, 1, &info, nullptr, &pipeline);
        const auto ms = std::chrono::duration<double, std::milli>(Clock::now() - start).count();
        check(result, kind);
        created.push_back(pipeline);
        std::printf("%s,%zu,%zu,%.6f\n", kind, a, b, ms);
        return pipeline;
    };
    std::puts("phase,vertex,fragment,ms");
    if (use_libraries) {
        VkGraphicsPipelineLibraryCreateInfoEXT part{VK_STRUCTURE_TYPE_GRAPHICS_PIPELINE_LIBRARY_CREATE_INFO_EXT};
        auto info = base;
        info.flags = VK_PIPELINE_CREATE_LIBRARY_BIT_KHR;
        info.pNext = &part;
        part.flags = VK_GRAPHICS_PIPELINE_LIBRARY_VERTEX_INPUT_INTERFACE_BIT_EXT;
        info.pVertexInputState = &vertex_input;
        info.pInputAssemblyState = &assembly;
        const auto input_library = create(info, "vertex-input", 0, 0);
        info.pVertexInputState = nullptr;
        info.pInputAssemblyState = nullptr;
        part.flags = VK_GRAPHICS_PIPELINE_LIBRARY_FRAGMENT_OUTPUT_INTERFACE_BIT_EXT;
        info.pColorBlendState = &blend;
        info.pMultisampleState = &samples;
        const auto output_library = create(info, "fragment-output", 0, 0);

        std::vector<VkPipeline> vertex_libraries, fragment_libraries;
        part.flags = VK_GRAPHICS_PIPELINE_LIBRARY_PRE_RASTERIZATION_SHADERS_BIT_EXT;
        info.pColorBlendState = nullptr;
        info.pMultisampleState = nullptr;
        info.pViewportState = &view;
        info.pRasterizationState = &raster;
        info.stageCount = 1;
        for (size_t i = 0; i < vertices.size(); ++i) {
            info.pStages = &vertices[i];
            vertex_libraries.push_back(create(info, "vertex-library", i, 0));
        }
        part.flags = VK_GRAPHICS_PIPELINE_LIBRARY_FRAGMENT_SHADER_BIT_EXT;
        info.pViewportState = nullptr;
        info.pRasterizationState = nullptr;
        info.pDepthStencilState = &depth;
        info.pMultisampleState = &samples;
        for (size_t i = 0; i < fragments.size(); ++i) {
            info.pStages = &fragments[i];
            fragment_libraries.push_back(create(info, "fragment-library", 0, i));
        }
        VkPipelineLibraryCreateInfoKHR link{VK_STRUCTURE_TYPE_PIPELINE_LIBRARY_CREATE_INFO_KHR};
        info = base;
        info.pNext = &link;
        for (size_t v = 0; v < vertices.size(); ++v) {
            for (size_t f = 0; f < fragments.size(); ++f) {
                const VkPipeline pieces[] = {input_library, vertex_libraries[v], fragment_libraries[f], output_library};
                link.libraryCount = 4;
                link.pLibraries = pieces;
                create(info, "fast-link", v, f);
            }
        }
    } else {
        auto info = base;
        info.pVertexInputState = &vertex_input;
        info.pInputAssemblyState = &assembly;
        info.pViewportState = &view;
        info.pRasterizationState = &raster;
        info.pMultisampleState = &samples;
        info.pDepthStencilState = &depth;
        info.pColorBlendState = &blend;
        for (size_t v = 0; v < vertices.size(); ++v) {
            for (size_t f = 0; f < fragments.size(); ++f) {
                const VkPipelineShaderStageCreateInfo stages[] = {vertices[v], fragments[f]};
                info.stageCount = 2;
                info.pStages = stages;
                create(info, "monolithic", v, f);
            }
        }
    }
    if (disk_cache) {
        size_t length = 0;
        check(vkGetPipelineCacheData(device, disk_cache, &length, nullptr), "size pipeline cache");
        std::vector<char> data(length);
        check(vkGetPipelineCacheData(device, disk_cache, &length, data.data()), "read pipeline cache");
        std::ofstream output(argv[3], std::ios::binary | std::ios::trunc);
        output.write(data.data(), length);
        if (!output) throw std::runtime_error("Could not save pipeline cache");
        std::printf("# cache saved bytes %zu\n", length);
        vkDestroyPipelineCache(device, disk_cache, nullptr);
    }
    for (auto it = created.rbegin(); it != created.rend(); ++it) vkDestroyPipeline(device, *it, nullptr);
    for (const auto module : modules) vkDestroyShaderModule(device, module, nullptr);
    vkDestroyRenderPass(device, pass, nullptr);
    vkDestroyPipelineLayout(device, layout, nullptr);
    for (const auto set : sets) vkDestroyDescriptorSetLayout(device, set, nullptr);
    vkDestroyDevice(device, nullptr);
    vkDestroyInstance(instance, nullptr);
    FreeLibrary(loader);
    return 0;
} catch (const std::exception& e) {
    std::fprintf(stderr, "%s\n", e.what());
    return 1;
}
