use crate::{ResourceError, store::ResourceType};

pub trait ResourceLoader: Send {
    type Backend: ?Sized;
    type Resource: ResourceType;
    type ResourceProperties: Clone + Send;
    type ResourceSourceData: Send;
    type ResourceBackendData: Clone + Send;
    type ResourceDependencies: Send;

    fn fetch(
        &self,
        descriptor: &<Self::Resource as ResourceType>::ResourceDescriptor,
    ) -> Result<Self::ResourceSourceData, ResourceError>;

    fn upload(
        &mut self,
        backend: &mut Self::Backend,
        source: Self::ResourceSourceData,
        dependencies: Self::ResourceDependencies,
    ) -> Result<(Self::ResourceBackendData, Self::ResourceProperties), ResourceError>;

    fn unload(&mut self, backend: &mut Self::Backend, data: Self::ResourceBackendData);

    fn flush(&mut self, backend: &mut Self::Backend);
}
